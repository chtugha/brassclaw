# B1 integration prerequisite: resolve dependency-health failures

Status: source investigation, 2026-11-29. Required before claiming green CI or
completing Bob. Finish the already frozen private-preparation acceptance first;
do not change its Cargo inputs during compilation/testing. Then execute this
subplan serially before resuming the ordinary Bob sequence. This is real migration
work, not an advisory ignore, renamed dependency or alternative approval owner.

## Verified trigger and scope

The `cargo-deny` job for Main `66cc40fff` reports:

- [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543):
  `chrono` 0.4.45 is unmaintained; no patched version.
- [RUSTSEC-2026-0555](https://rustsec.org/advisories/RUSTSEC-2026-0555):
  `chrono-tz` 0.10.4 is unmaintained; no patched version.
- [RUSTSEC-2026-0592](https://rustsec.org/advisories/RUSTSEC-2026-0592):
  `url` 2.5.8 has recursive nested-blob origin evaluation; fixed in >=2.5.9.

The actual lockfile includes direct workspace temporal consumers plus `cron`
0.13.0, vendored `monty` and `monty-types`, `postgres-types` 0.2.14 and
`serde_with` 3.23.0. Replacing direct imports alone cannot close the audit.
The initial bounded source inventory identifies 383 matching Rust/manifest files
under crates/src/tests. Include standalone manifests and the vendored VM too;
this count is navigation, never a completeness or runtime limit.

### Investigation checkpoints, not a selected replacement

The retained source/lockfile inventory is
`target/validation/b1-ci-dependency-inventory-20261129/inventory.json` (51
relevant manifests, nine tracked lockfiles). The subsequently captured
`metadata.json` and `resolved-temporal-edges.json` identify resolved dependencies
under the actual root `--all-features` command. Distinguish resolved edges from
enabled optional features: `serde_with` has only `alloc,default,macros,std`
enabled in that capture; its optional Chrono adapter is not evidence of an active
consumer. Do not patch a third-party crate to remove an unused optional adapter.

- [Jiff 1.0.3 Timestamp](https://docs.rs/jiff/1.0.3/jiff/struct.Timestamp.html)
  has approximately the -9999..9999 civil range. It is not a drop-in replacement
  for unrestricted historical Chrono timestamps. Python's independent 1..9999
  year contract does not establish the range of product DTOs or PostgreSQL data.
- [time 0.3.55](https://docs.rs/time/0.3.55/time/) provides `large-dates`
  (-999999..999999), parsing/formatting and serde. Its ordinary serde encoding
  must not replace the current RFC3339 wire format implicitly. Check leap-second
  interpretation too; range alone does not prove codec compatibility.
- The existing [postgres-types 0.2.14 codecs](https://docs.rs/postgres-types/0.2.14/postgres_types/trait.FromSql.html#types)
  support time's `OffsetDateTime` and civil types. Inspect the actual selected
  feature and source before changing SQL consumers; preserve microsecond
  precision, nullability and error handling.
- [tz-rs 0.7.3](https://docs.rs/tz-rs/0.7.3/tz/) and
  [tzdb 0.7.3](https://docs.rs/tzdb/0.7.3/tzdb/) expose explicit timezone rules
  and bundled IANA data. Their name lookup is case-insensitive; today's
  `ValidTimezone` uses Chrono-TZ parsing. Preserve the actual supported spelling,
  aliases and serialized names rather than silently widening or normalizing them.
- [Croner 5.0.1](https://docs.rs/croner/5.0.1/croner/) supports a Jiff backend,
  but that alone does not qualify the existing seven-field/year grammar or its
  scheduling semantics. Do not choose it from a similar method name.
- `tests/monty_legacy_baseline` deliberately uses upstream tag `v0.0.16`, and
  `tests/monty_v1_upgrade` uses upstream `v1.0.0`. These are actual historical
  comparison inputs used by CI, not application dependencies to rewrite into
  a current interpreter. Preserve their provenance and scope. Inventory and
  report their contained dependency exposure separately; neither their retention
  nor a successful comparison authorizes shipping an abandoned dependency.

No replacement library, new date limit or compatibility shim is implemented or
qualified by this investigation. Complete steps 3–4 before source conversion.

## Connected implementation steps

1. Preserve the original CI result, job URL, dependency versions and advisory
   texts. Inspect direct declarations, enabled optional features and all reverse
   dependency paths from Cargo metadata only after the current serial build ends.
   Include separate test workspaces/lockfiles. Reuse the existing native build
   owner/lock; do not run competing Cargo commands to perform the inventory.
2. Update `url` to a verified patched release compatible with the actual direct
   and transitive constraints. Check the release/source and locked checksum,
   update every applicable lockfile without unrelated upgrades, and exercise
   nested `blob:` origin handling in the existing URL/ingress owner. Do not
   replace the fix with an arbitrary URL-length cap or an advisory exemption.
3. Select the maintained temporal implementation after checking its **current
   actual APIs and adapters**, not by renaming the `chrono` dependency. The
   upstream advisory names Jiff and time as alternatives. Compare their supported
   date ranges, timezone databases, serde forms, checked arithmetic, Postgres
   timestamp codecs, cron support, and the vendored Python datetime contract.
   Record the concrete chosen versions/features and verified signatures here
   before dependent source edits. Do not invent a Chrono-emulating compatibility
   implementation or leave public consumers on an abandoned hidden dependency.
4. Inventory the observable contracts before conversion: UTC/non-UTC offsets,
   RFC3339/RFC2822 formatting, fractional precision, negative epochs, extreme
   supported years, missing/null values, checked overflow, monotonic versus wall
   clocks, timestamp SQL precision and ordering, local-date budget boundaries,
   IANA timezone/DST ambiguity and gaps, cron grammar and next-occurrence rules.
   Identify where re-encoding timestamps participates in immutable checksums,
   retained requests, evidence or identity. Preserve original bytes and historical
   interpretation; ordinary parsing must not rewrite stored originals.
5. Migrate the existing shared DTO/storage/calendar owners together with their
   callers. Use the maintained library's types and proven thin persistence/wire
   adapters only where required by real consumers. Keep one canonical implementation
   of each shared adapter in the existing owner. Replace/disable the transitive
   Chrono features in Postgres and serde adapters; migrate the cron consumer and
   standalone test workspaces as part of the same connected contract change.
   Confirm IANA data/support across supported platforms rather than silently
   changing timezone semantics to whatever an OS happens to provide.
6. Read `vendor/monty-control/BRASSCLAW.md` before changing the VM dependencies.
   Migrate its real datetime representation/operations and Python conversion,
   including serialization and process transport, without stubs or type coercions.
   Retain exact old worker artifacts needed by existing original tasks through
   B2's existing artifact/upgrade owner. Inspect that actual reader/loader; extend
   the proven missing boundary there before claiming old-worker restoration.
   Never replace an old pinned worker with the newly compiled binary under the
   same checksum. Unsafe upgrade remains blocked until the connected reader or
   explicitly supported drain/reconciliation contract is available.
7. Review the entire connected diff before compiling: no remaining active
   Chrono/Chrono-TZ dependency path, no new suppressions, no changed provenance,
   state-machine ordering, historical timestamp bytes or silent date narrowing.
   Reject unsupported values explicitly before mutation where an existing
   representation contract actually requires rejection; do not introduce guessed
   application date caps, truncate precision or use local clock defaults.
8. Compile the shared affected artifacts once and run focused real codec,
   persistence, auth-expiry, lease/cancellation, resource-period, scheduling/DST,
   event replay, retained-original and Monty/Python datetime cases. Reuse frozen
   old-wire fixtures for before/after semantics. Run affected strict lint and
   `cargo deny check --all-features` against the current advisory database;
   no zero/skipped case or merely direct-dependency removal closes the gate.
   Requalify affected native/component artifacts through the explicit development
   owner before shipping; installed startup continues to transfer exact shipped
   validation instead of rerunning qualification.
9. Update this result, changelog, actual ownership/upgrade status and the Bob
   handoffs. Publish through the ordinary required-check PR/merge path, without
   admin/bypass flags or weakened checks. Resume the interrupted Bob work after
   the dependency audit and connected regression gates actually pass. Preserve
   failures and unaccepted work until then; no claim of green CI in advance.
