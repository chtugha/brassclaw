# B1 integration prerequisite: resolve dependency-health failures

Status: scoped maintained-time/original-generation checks accepted; final-head hosted CI pending, 2026-12-23.

> **Current integration status — 2026-12-23:** The maintained-time source
> migration, actual previous-worker calendar/dump comparison and explicit original
> application continuation are implemented and have scoped native evidence below.
> Native application retention, selected product consumers and Root fixture
> completion now have scoped acceptance below. Final-head required hosted CI is
> still pending. Earlier dated open statements describe their historical
> checkpoints; they do not erase later evidence. Main merge requires those
> protected checks to pass on the published successor.


Required before claiming green CI or completing Bob. Private-preparation acceptance
and the local CI partition repair preceded this package. Execute the remaining
steps serially, with the retained-worker dependency below respected. This is real migration
work, not an advisory ignore, renamed dependency or alternative approval owner.

### Connected implementation order after the wire baseline

The Timestamp wire baseline and the discovered time-Tool formatting panic are
now locally accepted; see [the scoped record](../validation/2026-11-29-temporal-wire-baseline.md).
The representation/library migration itself is not implemented by those tests.

Do not treat the earlier instruction to finish every temporal step before any
ordinary Bob work as an independent architecture gate. Actual source inspection
established a required existing-owner dependency: `PackagedExecutableImage` in
`brassclaw_host_runtime/src/native_image.rs` retained only a `TempDir`, while
`private_task_catalogue` compares restored originals' worker checksums against
the current image in both preparation readback and original capture. This is
not durable cross-upgrade selection of the original worker. A new executable
cannot satisfy the original checksum by being given the same filename.

The [2026-12-22 packaged-file prerequisite](../validation/2026-12-22-pr3-packaged-worker-retention.md)
now qualifies exact bounded file archiving/restoration, startup-before-definition
retention/refusal and the actual nonexecuting utility caller on Darwin/Linux.
It does not qualify old-task/global-VM or native-vtable restoration across an
application replacement. The existing current-worker checksum refusals remain
effective; the connected upgrade/continuation gate below is still open.

Continue current-version B1 implementation, then use B2-06 item 5 and B2-07's
actual restore/continuation path to supply the original native/worker artifact
selection required by step 6 below. Execute the connected temporal migration
and its old/new artifact and wire acceptance through that same work before
B1-11/B2-10 publication/completion. This is an exact downstream dependency, not
an abandoned cleanup task: B2-06 links back to this subplan. No second artifact
service, renamed Chrono dependency, current-worker substitution or advisory
ignore is allowed. Existing checksum refusals remain effective throughout.
The current dependency gate stays explicitly unaccepted; no required-check bypass
or Main release is permitted while it remains red.

## Accepted URL checkpoint

All thirteen first-party direct URL requirements now require `2.5.9` or a
compatible successor. The application, isolated control and upstream-upgrade
lockfiles contain URL `2.5.9` plus its necessary `form_urlencoded 1.2.3` dependency.
No other package entries changed. Cargo initially also reselected unrelated
Windows/getrandom dependency edges; the update audit stopped, retained that
result, and the continuation preserved those original entries. Locked offline
metadata succeeds for each selected manifest. The source comparison workspaces
keep their actual upstream interpreter pins.

`oauth_dcr_protocol` rejects non-HTTPS discovery resources before origin lookup
and requires actual HTTP(S) endpoint URLs before comparing origins. This rejects
single blob wrappers as well as nested ones; existing caller TLS/loopback policy
still applies. Six actual DCR protocol cases pass, including the upstream nested
blob crash reproducer. The actual worker and full-feature Composition test program
build, and affected Reborn/Composition/PG all-target strict Clippy passes.
See [the exact acceptance](../validation/2026-11-29-url-origin-security.md).

`crates/brassclaw_monty_host/Cargo.lock` is a historical member-local file, not
the selected lockfile: that package belongs to the root workspace. It has not
been silently rewritten as a standalone workspace or counted as an independently
accepted build. Its old snapshot is not authority for a new invocation; ordinary
root/member builds use the corrected root lockfile. Preserve this distinction
when completing the remaining obsolete-lockfile inventory.

The complete dependency-health check remains open for Chrono/Chrono-TZ. Patched
URL versions and passing targeted tests do not establish green `cargo deny`.

## Additional verified temporal boundaries

Crates.io release checksums were verified before inspecting the actual sources
of Croner `5.0.1`, Jiff `1.0.3`, tzdb `0.7.3` and tz-rs `0.7.3`. The retained
inspection is `/private/tmp/brassclaw-temporal-source-review-20261129/`.

- Croner really supports required seconds/year fields and exposes the five-method
  `CronDateTime` adapter, allowing a maintained time backend without enabling its
  default Chrono feature. Its default DOM/DOW and weekday semantics differ from
  today's parser. The current `cron 0.13` uses AND and Sunday=1; wildcard years
  range from 1970 through 2100. Croner defaults must not silently reinterpret a
  retained expression. Establish the exact old grammar/profile and successor
  interpretation, including optional year and exhausted schedules, before switching.
- `time 0.3.55` exposes `PlainDateTime`, `SignedDuration`, `OffsetDateTime` and
  `UtcDateTime`. Use the current names. Its old aliases are not yet deprecated;
  the selected PostgreSQL adapter still uses them. `postgres-types 0.2.14` has
  `with-time-0_3`, but its Jiff features cover 0.1/0.2, not Jiff 1.0. Do not infer
  adapter compatibility from a library name alone.
- The existing canonical host Timestamp serializes AutoSi fractions (0/3/6/9
  digits), UTC `Z`, signed extended years and real leap-second fields. Its serde
  reader normalizes nonzero offsets to UTC. Jiff and time ordinary parsers do
  not preserve leap seconds; time constrains them to the preceding nanosecond.
  A drop-in ordinary serializer/parser would corrupt valid historical wire
  values. Capture actual golden contracts first; complete any strictly necessary
  legacy wire adapter at the existing Timestamp owner, without constructing a
  general Chrono-emulation facade. SQL and native calendar/clock consumers must
  use the connected maintained representation and existing persistence owner.
- Source inspection also found that `builtin.time` formats an untrusted format
  through `Display::to_string`, which can panic on an invalid directive. The
  temporal package must return its existing typed InvalidInput outcome instead.
  Add a real first-party dispatch regression for UTC and named-zone formatting;
  do not hide the panic with `catch_unwind`, a fabricated result or a new Tool.

The additional relaxed Timestamp JSON baseline is locally accepted on
2026-12-13: eleven fixed original/canonical pairs and eight rejected strings,
with actual public-type round trips and strict host-API lint. It captures
unpadded/whitespace/UTC forms, offset variants, excess fraction handling and an
offset leap second that a strict RFC 3339 replacement would not preserve.
See [the exact receipt](../validation/2026-12-13-pr3-relaxed-timestamp-wire.md).
These examples extend the compatibility baseline; they neither implement the
maintained representation nor close the advisory or retained-worker gate.

These are implementation prerequisites and findings, not a completed temporal
replacement or evidence that any successor worker/dump is compatible.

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

Registry/advisory recheck on **2026-12-13**: the [Chrono registry](https://crates.io/api/v1/crates/chrono)
now lists non-yanked `0.4.46`, released on December 10, with MSRV 1.62. Its
[active advisory](https://raw.githubusercontent.com/rustsec/advisory-db/main/crates/chrono/RUSTSEC-2026-0543.md)
still covers every version and lists no patched version. The
[Chrono-TZ registry](https://crates.io/api/v1/crates/chrono-tz) still lists
`0.10.4`, and its [active advisory](https://raw.githubusercontent.com/rustsec/advisory-db/main/crates/chrono-tz/RUSTSEC-2026-0555.md)
also lists no patched version. A Chrono patch bump alone therefore does not close
this dependency gate. No lockfile update or advisory exemption follows from this
read-only recheck. Observations are retained in
`target/validation/pr3-temporal-metadata-recheck-20261213.json`.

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

### Maintained shared timestamp implementation — in progress, 2026-12-22

Select the already locked `time 0.3.55` with `large-dates` for the neutral
Host API Timestamp and its calendar backing. Keep the existing Timestamp owner;
a thin private legacy wire adapter retains actual leap-second fields, AutoSi
precision, signed extended years and the existing relaxed JSON grammar. The
maintained calendar handles civil validation and offset arithmetic. This is not
a general Chrono API facade. Clock acquisition and failure policy stay with each
producer. The existing PG owner will own SQL adaptation, not Host API.

This shared-boundary conversion is intentionally unaccepted until its frozen
original wire fixtures and checked clock cases execute. A focused Host API build
before wider dependent edits is the development policy's critical shared-boundary
check: establish the maintained representation's historical wire/ordering/clock
contract before propagating it through SQL and authority consumers. It does not
establish their compilation, old-task/VM restoration, complete dependency removal
or a green advisory gate. No partial migration is ready for publication.


### Serialization patch selection — 2026-12-13, scoped native checks passed

The PR's `bd64e6f` cargo-deny job
[151098661752](https://github.com/chtugha/brassclaw/actions/runs/49119884221/job/151098661752)
also reports serde_json 1.0.151 advisories
[RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html),
[0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html) and
[0659](https://rustsec.org/advisories/RUSTSEC-2026-0659.html), plus yanked
serde/core/derive 1.0.229 and pin-project-lite 0.2.17. Preserve this failure;
the temporal migration below remains independently required.

Selected published non-yanked patches, verified through crates.io metadata and
archive checksums before source conversion:

| Package | Version | SHA-256 | MSRV |
| --- | --- | --- | --- |
| serde | 1.0.230 | `8437a8b4601ee770ce0c773480d21c760ee62f8fd64acfa662c4ab70a984f7a9` | 1.71 |
| serde_core | 1.0.230 | `10d1b8f4d9b0d838d1d99669695e4f1624eee663c864b8082bf19e9ee97d9d28` | 1.71 |
| serde_derive | 1.0.230 | `b0ae7ca74a3d1f19b1f0505dd53c9be96d8f4b54175516764124da7422cfb85e` | 1.71 |
| serde_json | 1.0.157 | `debc07d7854b58dfc9e9b75c1ed833dbc8fa7e5a1458fc0c7e33d217567eb9cc` | 1.71 |
| pin-project-lite | 0.2.19 | `f120c8d5021b34abd2f2ffd7ee96687cbcd6c54a3e68d86b6169f4a5cd480ffe` | 1.37 |

These satisfy the workspace MSRV. Keep serde's existing derive and JSON's
existing production features. The JSON preserve_order feature adds its foldhash
0.2 dependency; inspect the resolved edge rather than allowing unrelated package
upgrades. Test-only raw_value exercises rejection of invalid borrowed RawValue
maps and nested private RawValue input; it does not change runtime admission.
Also exercise non-ASCII boolean-key errors, existing deep shared JSON cleanup,
canonical timestamp/wire fixtures and affected architecture boundaries. Never
execute the undefined-behavior reproducer against the vulnerable old version.

Update the current application lock precisely under the existing Cargo lock;
inventory independent historical test locks separately and preserve their
comparison provenance. Local contract execution and immutable remote compilation
must use the reviewed new graph. Actual rebuilt worker bytes receive a new
identity; ordinary codec tests do not establish old-worker upgrade restoration.
The existing retained-worker prerequisite in step 6 remains open. No advisory
ignore, safety-check change or green-CI/installed-uptake claim follows from this
selection. Record observed acceptance separately after execution.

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
   `cargo deny --locked --all-features check` against the current advisory database;
   no zero/skipped case or merely direct-dependency removal closes the gate.
   Requalify affected native/component artifacts through the explicit development
   owner before shipping; installed startup continues to transfer exact shipped
   validation instead of rerunning qualification.
9. Update this result, changelog, actual ownership/upgrade status and the Bob
   handoffs. Publish through the ordinary required-check PR/merge path, without
   admin/bypass flags or weakened checks. Complete this gate through the
   connected B1-11/B2-06/B2-07/B2-10 sequence above. Preserve
   failures and unaccepted work until then; no claim of green CI in advance.

### Native migration progress — 2026-12-22

The maintained implementation is still the selected `time 0.3.55` with the shared
Host API timestamp wire boundary and the PostgreSQL owner's binary adapter.
The following are independently checked native work-package results, with their
original source, feature, profile, executable and case evidence retained by the
existing validation owner. Counts overlap, particularly the architecture cases;
they are not an aggregate test total.

| Accepted work package | Observed scope |
| --- | --- |
| HostRuntime Time Tool/daily log, r2400–r2403 | 739 HostRuntime/architecture cases and strict lint; 34,912 frozen original Time Tool observations. Explicit fixed-offset field conversion preserves the original leap-marker representation. No RFC2822 expansion of the Tool grammar. |
| Traces, r2404 | 134 Traces/architecture cases and strict lint. Confirmed submission, revocation and delivery survive an unavailable optional date; retry arithmetic is checked before mutation. Local stores and mock network fixtures, not a hosted-service qualification. |
| Engine, r2405–r2410 | 619 distinct Engine/architecture cases and strict all-target/all-feature lint, including real temporary PostgreSQL cursor decoding. Mandatory observations fail technically before lease mutation; nonexpiring validity is lazy. The OS-clock adapter explicitly uses Monty's existing ±23:59:59 offset bounds: the maintained library itself supports a wider range. |
| Auth returned-result custody, r2408/r2413 | 170 applicable Auth/architecture cases and strict lint. Returned refresh, callback, DCR registration and DCR cleanup metadata can retain the prior genuine date when a new observation is unavailable. Actual empty-204 deletion proof, original dispatch claims and publication requirements remain separate. The cleanup continuation reran its two expanded cases and reused the unchanged 168 cases. |

Engine checks used the actual preserved original packaged worker, whose executable
identity remained unchanged. This establishes that tested host-caller scope; it
does not qualify a newly rebuilt worker or general cross-upgrade restoration.
The shared PostgreSQL test instances were stopped and their process end verified.

Composition's remaining clock producers, SQL readers/writers and product callers
are still being migrated. Prepared, unapplied changes are not accepted runtime
support. The vendored interpreter's datetime representation, historical hashes
and dump compatibility, exact original-worker selection or a supported durable
drain/reconciliation boundary, remaining dependency edges and final required CI
are still open. These local results do not close step 6 or the PR merge gate.


### Connected migration and original-generation results — 2026-12-23

The existing Host API Timestamp and PostgreSQL codec now use the maintained
representation through their actual consumers. The [exact legacy SQL import
acceptance](../validation/2026-12-23-pr3-temporal-import-offset.md) preserves local
offsets and original wire forms, alongside the actual PostgreSQL microsecond and
leap behavior. [Connected progress](../validation/2026-12-23-pr3-temporal-connected-progress.md)
records Workflow, Architecture and relevant strict feature-union checks.

The [actual old/new calendar and worker acceptance](../validation/2026-12-23-pr3-temporal-worker-calendar.md)
qualifies the real maintained Monty representation, historical hashes, idle and
suspended dumps and utility transport. Active root/vendor/control dependency
graphs no longer contain Chrono/Chrono-TZ; cargo-deny passes its four checks without
an advisory exception. Historical comparison workspaces remain original evidence.

The existing installation owner now retains the actual captured application
image with its packaged worker before publishing dependent catalogues. Explicit
whole-generation restoration selects the original application and native handlers
before newer migrations/runtime access to its database. The [published Linux
application continuation](../validation/2026-12-23-pr3-original-application-continuation.md)
verifies genuine committed awaiting-preparation Source work discovered after an
orderly restart, and same-ID settled readback without replay. It checks the exact
old application/worker, one global owner and normal process ending. The
[operator procedure](../operations/retained-application-generations.md) defines
this supported route and its limits.

These results supply the explicit original-generation route needed by temporal
step 6. They do not implement a new application's old native vtable, authored
catalogue-base upgrades, arbitrary suspended server crash checkpoints or replay
of unknown native effects. B2 retains those broader requirements; its whole
completion is not asserted here. [Native retention and selected consumers](../validation/2026-12-23-pr3-native-application-and-consumers.md)
now cover 66 applicable cases (63 retained passes and three fresh corrected
passes), including real startup corruption refusal and the current embedded
changelog. Affected six-owner strict checks and formatting pass. TUI/Ingress
retain their separately scoped unchanged-behavior results; the CLI's actual 22
trace cases pass. [Root fixture completion](../validation/2026-12-23-pr3-root-temporal-fixtures.md)
records the actual selected parity pass, shared fixture compilation and completed
strict supported feature union. These counts overlap other receipts and are not
an aggregate full-workspace execution. Final-head protected Tests and Code Style,
including the actual default Root partitions, remain the hosted merge gate on
PR #3. Their observed results belong to that published commit; no advance CI
success or broader B2 completion is asserted.
