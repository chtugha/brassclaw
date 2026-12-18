# Trigger Cron search compatibility

Trigger scheduling now uses Croner 5.0.1 with only its `std` feature. The old
`cron` calendar is a development-only comparison oracle. The retained normalized
grammar, including its whitespace/comma handling, is maintained by Triggers;
adapted syntax combinators retain the original MIT copyright and permission.
Croner's optional Chrono/Jiff backends are disabled. The current Host API
Timestamp and Trigger clocks still use Chrono; its advisory remains unresolved.

The existing five/six/seven-field admission, zero-seconds requirement, minimum
minute cadence, upcoming-time check and serialized expression remain unchanged.
Selections retain years 1970–2100, Sunday=1 through Saturday=7 and combined
day-of-month/day-of-week constraints. Search retains the original one-second
advance, fractional and leap-second handling, finite-year exhaustion and error
classification/message. Out-of-range checked arithmetic returns no slot.
Trigger identities, persistence, claims and poller/submit ownership are unchanged.

The new lock records are Croner and its three optional Jiff 1.1.1 packages.
All original package identities, checksums and resolved dependency edges are
preserved; existing Jiff references gain version qualification where necessary.
Only Triggers gains Croner/nom edges. Cargo accepts this bounded lock with
`--locked`. The actual normal Trigger graph excludes the old `cron` calendar and the
optional Jiff 1 backend; this does not remove all Chrono consumers.

R1187 qualifies the five exact product files in an isolated checkout of published
`fe1b483a72ff0c3aebf33641ebdd892c61bbc30f` on the designated `brassclaw2` application
test host. All **68 actual all-feature library tests pass**, with no failed or
ignored cases. These include **539 grammar comparisons**, **3,643 next-slot
comparisons** covering fractions, leap-second data and year boundaries, and four
original parser-error comparisons through `TriggerSchedule::cron`.
Rust 1.98.0 uses the ordinary optimized test profile with debug assertions and
overflow checks. Strict affected all-target/all-feature Clippy passes. The real
dependency-boundary case passed in R1186 and is reused with the same exact graph.

R1186 passed its 67 tests, Clippy and the boundary case, then failed because the
remote toolchain lacks `rustfmt`. All four identical final Rust files pass the
installed native `rustfmt 1.9.0-stable` check. R1187 preserves the original error
message and adds its regression; no remote formatter installation is claimed.
Earlier lock preflights rejected optional-package and unrelated-edge changes;
the failed missing-import compilation and SSH command-length failures retain
their original results. No test assertion or cadence limit was relaxed.

Final sources and the test program remain unchanged through R1187; all owned
command groups settle, its final notification is received and its session ends.
The retained test program SHA-256 is
`80b8bf2435bd2dbad10e83ca7b80d3e7b52966d16cf7597631330aac2ae9ab18`;
the bounded lock SHA-256 is
`a6f322091ee025b711256e425c2dc3f66444e67ad4dca5d5c27dc35c4277ceb4`.
Exact source hashes, actual inventories and the scoped result are retained in
`target/validation/pr3-trigger-cron-linux-r1187/verified-remote-result.json`.
This is actual Trigger-library acceptance, not live PostgreSQL, native runtime,
public Timestamp/clock migration or full product acceptance.

The identical integrated files also pass native `cargo fmt --check -p
brassclaw_triggers`. Native root `cargo deny --locked check` (R1189) preserves the
original policy and source: bans, licenses and sources pass; its sole error is
the existing `RUSTSEC-2026-0543` Chrono advisory. Overall exit 1 is retained.
`target/validation/pr3-trigger-cron-dependency-r1189/result.json` records that
separate result; its final notification is received and session ends.

## Root CLI shim drops its unused calendar dependency

Source inspection finds the only remaining `cron` Rust consumer in the Trigger
comparison tests. The obsolete root routine dependency and its single root
lock edge are removed. Package versions/checksums and every other lock record
remain unchanged; the development oracle stays available.

R1190 admits the complete checked Alias/Trigger source into the isolated checkout
and compares the actual root normal graphs before/after: default packages
555→554, all-feature packages 593→592. Only `cron 0.13.0` disappears; all remaining
package versions and feature-context profiles are identical. The existing actual
architecture program evaluates these exact current manifests: one boundary case
passes, none fail or are ignored. Its source/program and owned command groups
settle unchanged; notification receipt and session end are confirmed.

Native `cargo tree --offline --locked --invert chrono --workspace --edges normal
--depth 1` independently confirms 34 normal direct Chrono parents and no normal
`cron` calendar. No root Rust implementation or feature declaration changes.
This is dependency/feature invariance evidence, not fresh product compilation or
an advisory fix. The unchanged package inventory/policy reuses R1189's separate
license/source/ban checks and retains its Chrono advisory limitation.
The new lock SHA-256 is
`bc8e95adb4957e77b0c8b4ed6e5cc3bc490df9573de7bb8a1cceac91d3529241`;
details are in `target/validation/pr3-root-cron-linux-r1190/verified-remote-result.json`.
