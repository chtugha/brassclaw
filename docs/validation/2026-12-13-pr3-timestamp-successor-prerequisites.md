# PR3: maintained timestamp successor prerequisites

Cargo-deny still rejects Chrono under RUSTSEC-2026-0543. These private
experiments resolve specific compatibility questions for a maintained
`time`-based successor; they do not replace the public Host API Timestamp,
remove Chrono, migrate actual clock/database callers or qualify the worker ABI.
No advisory exemption is added.

## Historical wire contract

[Run 49419485207](https://github.com/chtugha/brassclaw/actions/runs/49419485207)
executes the four unchanged Host API wire tests against the private candidate,
plus two differential/ordering tests. All six pass, with zero failed or
ignored cases. The differential test compares 14,250 accepted/refused inputs
and exact serialized outputs against the original Chrono implementation;
3,116 inputs are accepted. It also checks 36 ordering pairs. Covered behavior
includes signed extended years, negative epochs, fractional precision,
UTC/offset normalization, relaxed historical grammar and leap seconds.

That workflow remains **failed** because strict all-target Clippy rejected
two unnecessary `pub` declarations in private test support. The visibility-only
correction in
[run 49420253570](https://github.com/chtugha/brassclaw/actions/runs/49420253570)
passes strict Host API all-target Clippy. It reuses the actual six tests above;
it does not claim another execution of them. The preceding run 49419004010
failed compilation before executing tests because the initial isolation missed
Audit's clock constructors. Public callers remain unchanged in the corrected
experiment.

## Arithmetic and SystemTime conversion

[Run 49425066752](https://github.com/chtugha/brassclaw/actions/runs/49425066752)
tests private head `3406d87b1abba1dcfee437f2ebf7aefad1e46455`. Both actual
integration tests pass, with zero failures or ignores, and strict Host API
all-target Clippy passes. The real test executable uses the ordinary optimized
test profile with debug and overflow checks; its SHA-256 is
`a3fdc8b15cd8421b856344ee7c921a7116a4a25e824f8ebb3d88b9cf2d6ffe74`.

The tests compare 630 checked additions/subtractions and 225 signed-duration
results with the original implementation, including leap-second fractions,
day boundaries, signed extended years and duration extrema. Forty-two actual
SystemTime conversions cover both sides of the Unix epoch and the original
year boundaries. Forty-seven extreme/out-of-range operations are refused.
The actual compiler/test process groups have ended and source/program hashes
remain unchanged. The six earlier wire tests are reused, not rerun here.
The actual program and logs remain in
[artifact 16825004832](https://github.com/chtugha/brassclaw/actions/runs/49425066752/artifacts/16825004832).

## Connected cutover remains open

Clock acquisition/error propagation, PostgreSQL binary timestamp precision
and boundaries, actual deadline/resource callers, scheduler behavior and
vendored Monty date/time/checkpoint compatibility still require their owning
implementations and acceptance. A JSON comparison is not SQL or checkpoint
compatibility. The public alias and production dependencies are unchanged;
these scoped results do not make the dependency gate or the full PR green.

## Binary PostgreSQL compatibility prerequisite

The private candidate's SQL adapter is compared with the actual
`postgres-types` Chrono implementation, preserving binary microseconds relative
to J2000 and truncation toward zero. It does not substitute a timestamp text
cast, which can round differently. The production Host API alias, manifests,
lockfile and database callers remain unchanged; this adapter exists only in
the private integration-test module, not as a new persistence dependency of the
shared authority crate.

[Run 49432402389](https://github.com/chtugha/brassclaw/actions/runs/49432402389)
passes the actual dedicated temporary PostgreSQL case: twelve original and
successor writes preserve identical stored instants and binary bytes, twelve
historical columns survive successor updates, and two server range refusals
match. The client connection and its task finish; the fixture stops its own
server and verifies no remaining process or postmaster file before deleting
only its temporary resources. Its overall workflow nevertheless fails: the
separate comparison fixture incorrectly assumes every value the old driver
can encode must also decode within its original year range. Strict Clippy is
skipped in that failed run. These outcomes retain their separate meanings.

[Run 49433003128](https://github.com/chtugha/brassclaw/actions/runs/49433003128)
corrects that comparison fixture without changing the candidate, driver
dependencies, production sources or actual SQL case. The one binary test now
passes all 150 encoding/decoding comparisons, thirteen range vectors, ten
malformed byte lengths and four wrong SQL types. It explicitly requires the
one shared old-driver decode refusal at `+262142-12-31T23:59:60.5Z`; a different
refusal or mismatched acceptance fails. Strict Host API all-target Clippy also
passes. The already successful actual SQL case is reused, not rerun or counted
as a second new database execution. Both test programs use the ordinary
optimized test profile with debug assertions and overflow checks.

The candidate SHA-256 remains
`56f50b1bacb2bd3e179c5530dd789dce709dd16a5834061c57890add522c066a`;
the corrected binary-test program is
`3554d6f9fd01742ecd3ccf6bb0db00b111d0055ce3ca62776f06e476ec7437bb`.
The first failed and second successful Screen envelopes are each received and
their sessions end. Scoped results, actual compiler identities and confirmed
fixture cleanup are retained under
`target/validation/pr3-timestamp-postgres-linux-r1171/verified-sql-result.json`
and
`target/validation/pr3-timestamp-postgres-binary-linux-r1173/verified-binary-result.json`.
This establishes a binary-adapter prerequisite only. Actual production clock,
database/scheduler and vendored-worker/checkpoint migration, downstream caller
acceptance and removal of the Chrono advisory remain open.

## Existing Timestamp reuse by Conversations and Outbound

The two consumers now name the existing Host API `Timestamp` alias instead of
repeating its identical Chrono type. Conversations keeps Chrono as a development
dependency; Outbound already has that development dependency. Their public data,
JSON, SQL decoding, clocks, Host API alias and root lockfile remain unchanged.
The normal graph has 35 direct Chrono parents instead of 37; both consumers still
receive Chrono transitively. This preparation does not resolve its advisory.

Private Linux run [49438964484](https://github.com/chtugha/brassclaw/actions/runs/49438964484),
head `569064255c09e9d9b4bcd0be318c0ebe86067a3b`, qualifies the five exact product
files against published parent `fe1b483a72ff0c3aebf33641ebdd892c61bbc30f`.
All 113 actual tests pass: Conversations library 8, inbound contract 50,
filesystem contract 3, Outbound library 30 and outbound-policy contract 22;
none fail or are ignored. Strict all-target/all-feature Clippy for both packages
and the actual dependency-boundary case pass. This uses Rust 1.100.1 and the
ordinary optimized test profile with debug assertions and overflow checks.
Sources and actual program hashes remain unchanged through the run. No live
PostgreSQL-server execution or native runtime qualification is claimed.

R1174 failed before compilation because its Cargo-tree collector did not strip
ANSI colors. R1175 corrects only that collector; product bytes and test selection
are identical. Both final notifications are received and sessions end. Actual
program identities, selections and results are retained in
`target/validation/pr3-timestamp-consumers-linux-r1175/verified-remote-result.json`;
remote artifact `16833042657` retains the five programs and logs.

## Existing Timestamp reuse by Threads preview DTOs

The two preview `updated_at` fields now use the same existing Host API alias.
Threads retains Chrono only as a development dependency; its normal PostgreSQL
adapter feature, actual timestamp representation, clocks, JSON and root lockfile
are unchanged. Chrono remains transitive, so this is not advisory remediation.

R1191 qualifies the exact two-file candidate on the authorized `brassclaw2` SSH
test host, reusing the owned checkout and target after the prior run settled.
The checkout starts from published `fe1b483a72ff0c3aebf33641ebdd892c61bbc30f`
with the twelve exact already checked product/configuration files from local
parent `294b74504c127752339f2b200ceba182898c9267`. Rust 1.98.0 builds the actual
all-feature library and two existing contract programs in the ordinary optimized
test profile with debug assertions and overflow checks. All 99 tests pass:
library 41, session contract 43 and filesystem-service contract 15, with no
failures or ignored cases. Strict all-target/all-feature Threads Clippy and the
actual current-manifest dependency-boundary case pass. Native exact-source
rustfmt also passes. Source and program hashes remain unchanged through the run;
owned command groups settle, the final Screen notification is received and its
session ends. Exact identities and selections are retained under
`target/validation/pr3-thread-timestamp-linux-r1191/verified-remote-result.json`.
The filesystem service contracts use a mounted in-memory backend; this does not
establish OS-disk durability, live PostgreSQL or native runtime acceptance.

## Producer-owned Audit clock

Audit's neutral Host API builders now receive an explicit `Timestamp`. The
existing approval resolver takes the same fresh system-clock observation at
its owning service boundary. It retains best-effort emission, redaction and
approval/denial outcomes. All existing Event and Projection callers pass their
own timestamp. The Host API alias, serialized fields, manifests, SQL adapters
and lockfile remain unchanged; this does not remove Chrono or resolve its
advisory.

Native macOS R1232 validates the exact six-file candidate against parent
`c4e22c302441c19d7d5b6c504eb23ce0cfbf06e8`. The existing programs pass with no
failures or ignored cases: Host API contract 55, approval-resolution contract
14, durable-log contract 34 and replay-projection contract 52. This includes
the actual approval producer's approve/deny and failed-audit-sink paths and
an exact caller-supplied historical wire timestamp. The current-manifest
dependency-boundary case and strict all-target Clippy for all four affected
packages also pass. No database or changed projection-shape acceptance is
claimed. The test implementations are the existing in-memory/reference logs
and resolver fixtures, not a production persistence backend.

The four caller programs are rebuilt in the ordinary optimized test profile
with debug assertions and overflow checks; the unchanged architecture program
is reused. Source and program hashes remain stable through the batch. The
canonical target retains `validation/pr3-audit-clock-native-r1232/` with the
reviewed patch, source hashes, actual Cargo artifacts, logs and `completed.json`.
The final notification is received and the Screen session has ended.

## Checked Trust clock and invalidation custody

The Trust clock now returns a checked `Result<Timestamp, TrustError>`.
Unrepresentable wall-clock observations fail evaluation before source lookup
or mutation. `mutate_with` captures one observation before invoking its
closure and reuses it through both policy decisions and synchronous grant
invalidation. A second clock failure after commit can no longer interrupt
that publication. Ordinary later evaluations acquire their own time. The
production host-runtime caller maps clock failure to its existing sanitized
authorization refusal before dispatch, including requests carrying valid
grants and a forged privileged decision.

Native R1237/R1238 qualify the exact eight-file candidate against parent
`e76458338fa951de9466549fb419b08f8436a4ff`. All 43 Trust library tests and five
production Trust caller tests pass, with no failures or ignores. They include
both sides of the Unix epoch, fractional negative instants, range refusal,
mutation refusal before its closure, and a one-observation revocation whose
next clock read fails. The actual dependency-boundary case and strict Trust
all-target / Host Runtime library-and-selected-caller Clippy also pass.

R1237 successfully builds both ordinary optimized native programs and runs
the 43 Trust cases, then stops at the disk-reserve guard before executing the
Host Runtime cases. After inspected package-only Reborn and LLM cache cleanup,
R1238 reuses both unchanged programs and executes only the five outstanding
caller cases, lint and boundary check. No compiled program is deleted by that
cleanup; protected evidence hashes remain unchanged. The final notifications
are received and both Screen sessions end. Actual source manifests, Cargo
artifacts, native unwind-section checks and logs are retained under the canonical
target's `validation/pr3-trust-clock-native-r1237/` and `r1238/` directories.

Trust's direct Chrono dependency moves to development dependencies. The Host
API alias, wire representation, SQL adapters and lockfile remain unchanged;
Chrono is still transitive and its advisory remains open. This is a connected
clock/error-boundary prerequisite, not a maintained Timestamp or worker cutover.

Linux R1239 independently passes the same 43 Trust tests, five production
caller cases and actual current-manifest boundary case, plus both scoped strict
Clippy checks. It builds the exact `e96735969` source snapshot on the authorized
`brassclaw2` host with Rust 1.98.0. Its full snapshot archive SHA-256 is
`72c07536cb27fc8c298f3bad62b9d5bd7f131df22190a43cafc3fe21b56b3dec`.
The normal graph confirms Trust has no direct Chrono edge. No PostgreSQL test
or broader runtime/worker acceptance is claimed.

The R1239 envelope nevertheless fails: its final protection check detects that
the new architecture executable replaced an older qualified executable at the
same target filename. R1240 preserves all three new passed programs before
attempting recovery. Cargo initially reports the newer-root executable as fresh
for the old root; R1241 forces only the unchanged old test source to recompile.
That reconstruction has a different hash, so the earlier binary is **not**
reported as restored. Its original sources/logs and the other three protected
Threads programs remain available and unchanged. No tests are repeated during
recovery. R1242 collects the passed current-source results with this historical
artifact loss explicitly disclosed in
`validation/pr3-trust-clock-linux-r1242/verified-scoped-result.json` on the native
target. The current programs remain separately retained on the test host.

## Shared checked conversion and Audit producer failure policy

The pure checked SystemTime conversion and its two boundary tests move from
Trust into the existing Host API timestamp owner. `Timestamp` remains the
identical Chrono alias; the shared helper reads no clock and chooses no service
failure policy. Trust retains its checked evaluation and one-observation mutation
contract. Approval audit skips an unrepresentable timestamp without changing an
already persisted approval/denial or issued lease. The Memory audit adapter
returns its existing sink error without appending a fabricated audit envelope.
That adapter emits facts after memory effects; this is not a rollback guarantee.
Projection's direct Chrono edge moves to development dependencies. No SQL,
lockfile, public clock service, worker or serialized timestamp format changes.

Native R1243 passes 34 Host API library tests, 41 Trust tests and the actual
current-manifest dependency-boundary case, with strict all-target Clippy for
both packages. The two conversion tests moved between these owners; they are
not additional Trust cases. The ordinary optimized programs retain debug
assertions, overflow checks and verified native unwind sections. Prior Trust
and Host API programs are copied and hash-verified before any output overwrite.

Linux R1244 qualifies the exact nine-file candidate against parent
`e96735969a99db6e7cf6d51a85e951c8afd0bbe9`, reusing the verified immutable
R1239 archive plus the exact changed files in a fresh source directory. Its
120 actual tests pass: Host API library 34, Trust library 41, Approval library
1, approval-resolution contract 14, Projection library 25, memory significant
events contract 2, memory prompt-safety contract 2 and dependency-boundary case
1. Neither failures nor ignored cases occur. The new Approval case covers both
approve and deny with an unavailable audit clock; the new Memory case covers
both sink methods. Existing producer contracts use in-memory stores and durable
log references, not a live PostgreSQL server.

Strict all-target Clippy passes for all four affected packages. Rust 1.98.0
builds the actual Linux programs in the ordinary optimized test profile with
debug assertions and overflow checks; every selected changed-root executable
is freshly compiled. Selected-prefix prior programs are preserved before
compilation, and accepted programs receive separate immutable copies. Source
and retained-program hashes stay unchanged. Owning process groups settle,
both final notifications are received and both Screen sessions end. Actual
manifests, programs and logs remain under native target
`validation/pr3-shared-clock-native-r1243/` and
`validation/pr3-shared-clock-linux-r1244/`, and test-host `evidence-r1244/`.
Chrono remains transitive; this does not resolve its advisory or the full CI.

## Native ProductAdapter reception clock and shared timestamp fields

The existing native runner now checks its wall-clock observation before stamping
trusted inbound context. Unrepresentable time returns the sanitized, retryable
`ClockUnavailable` before workflow submission or immediate protocol ACK. It
releases the admission permit, so the original unacknowledged delivery can retry
after clock recovery. The injected observation callback remains private; adapters
gain no trusted-time constructor or authority. Inbound/outbound fields reuse the
identical Host API `Timestamp`, with unchanged serialization, and the Adapter's
direct Chrono dependency moves to development dependencies.

Linux R1247 qualifies the five-file candidate against parent `c6f81f0e9` using the
verified immutable source archive plus exact overlays. All 173 actual cases pass:
Adapter library 111, adapter contract 21, review findings 16, slash command 5,
registry contract 13, manifest ingestion 6 and dependency boundary 1. The new
runner case checks both synchronous and immediate-ACK methods, zero workflow
submissions or tracked tasks after clock refusal, released admission and normal
retry after recovery. These are native runner/trait contracts with recording
workflow implementations, not live protocol HTTP or guided Auth acceptance.

Strict all-target/all-feature Clippy passes for Adapters and its Registry
consumer. Rust 1.98.0 builds each actual selected program freshly in the ordinary
optimized profile with debug assertions and overflow checks. Previous selected
programs are copied before compilation; accepted programs are retained separately.
Source and program hashes remain unchanged and owning groups settle. The final
notification is received and the Screen session ends. Native exact-source
format/diff review and applicable unchanged Host API conversion evidence are
reused; this batch adds no macOS Adapter compilation. The independent acceptance
is retained under native target `validation/pr3-adapter-clock-linux-r1247/accepted.json`
and test-host `evidence-r1247/`. Chrono remains transitive, and the dependency gate
and public uninstall remain open.

## Independent Control lockfile after checked-clock publication

The first `5423b3f85` Linux Contained Monty job stops before compilation: its
`cargo build --manifest-path tests/monty_control/Cargo.toml --locked --bins`
detects two stale direct dependency edges. Trust and ProductAdapters now use
Chrono only in their own development dependencies, which are not dependencies
of this independent Control workspace. Remove those two `chrono` entries from
its existing lockfile. Parsed before/after comparison verifies that every package
version, checksum and other dependency edge is unchanged. The other three
independent test workspaces contain neither affected package and are unchanged.

Native R1248 passes full `cargo metadata --locked --offline` resolution: 562
packages, with no lockfile mutation and the canonical native target retained.
The admitted immutable Linux source passes `cargo metadata --locked` filtered
to `x86_64-unknown-linux-gnu`: 490 platform-relevant packages, the same corrected
lockfile and neither stale normal edge. Earlier offline attempts stopped on
missing cached source archives; the final locked invocation downloads those
archives without changing the resolution. Both the admitted source and its
qualified R1247 base remain unchanged. The final notification is received and
the Screen session ends. Evidence is retained in native target
`validation/pr3-control-lock-r1248/` and test-host `evidence-r1248/`.

This verifies dependency resolution, not another runtime or Control test pass.
The already qualified clock code is unchanged; the next exact-head CI must run
the actual locked build and retained Control cases. Chrono remains transitive,
and the advisory gate remains unresolved.

## Checked Authorization expiry and retained lease callers

Authorization now obtains expiry observations through the existing Host API
checked SystemTime conversion. An unavailable clock produces a technical denial
for expiring grants and a typed `ClockUnavailable` lease failure before status
or invocation-count mutation. Memory, filesystem CAS and PostgreSQL locked-row
guards retain their existing ordering. Lease-backed dispatch/spawn uses checked
lookups; default trait adapters preserve stricter legacy grant overrides.
Capabilities projects the new error without converting it into approval.
Authorization's direct Chrono edge moves to development dependencies. The
independent Control lockfile removes only that normal edge; all versions,
checksums and other edges are unchanged.

Linux R1251–R1255 qualifies the exact candidate against parent
`4dcc6e852968a3d34e4edb1e54bb2b97d079b292`. There are 186 distinct passing
cases: Authorization 78 (including eight actual PostgreSQL cases), Capabilities
88, Approval resolution 14, Host Runtime production trust 5 and dependency
boundary 1. Five new regressions cover real memory/filesystem refusal and
recovery, expiring versus non-expiring grants, one observation per decision and
preservation of a stricter legacy grant override. Existing caller contracts
cover the connected dispatch, spawn, resume and approval consumers.

Intermediate failures remain recorded. R1251 stops before tests when the
Architecture executable is unexpectedly reused. R1253 freshly compiles that
target, then finds an invalid virtual root in the new filesystem fixture after
39 contract/PostgreSQL and seven library passes. R1254 changes only that fixture,
freshly compiles its library and repeats only the failed case; all subsequent
consumer cases pass. Its Architecture invocation fails before metadata because
the isolated HOME hides Rustup configuration. R1255 repeats only Architecture
with the original toolchain paths supplied explicitly, then passes strict
all-target/all-feature Clippy for Authorization and Capabilities. Successful
unchanged cases are reused, not counted as new executions.

Rust 1.98.0 builds the selected programs in the ordinary optimized profile with
debug assertions and overflow checks. Independent acceptance verifies 10,333
source entries including modes and links, 23 selected program copies, four prior
protected programs and the earlier library executable for its seven reused
passes. The Architecture program reads R1251's manifest directory; its case
checks Cargo metadata only, and all relevant manifest/lock/configuration inputs
are identical to the corrected R1254 source. This is current dependency-graph
evidence, not a claim that the executable was rebuilt in R1254.

Native locked/offline Control metadata passes with 562 resolved packages;
Linux locked metadata also passes, and Authorization has no normal direct
Chrono edge. Native source review and applicable shared conversion evidence
are reused; no new macOS compilation is claimed. Dedicated temporary PostgreSQL
fixtures and child groups end before their resources are removed. Final
notifications are received and the Screen sessions end. Actual logs, source and
program identities remain in native target
`validation/pr3-authorization-clock-linux-r1255/accepted.json` and referenced
R1251/R1253/R1254 records, with test-host `evidence-r1251/`, `evidence-r1253/`,
`evidence-r1254/` and `evidence-r1255/`.

The unavailable-clock injection covers memory and filesystem callers, not
PostgreSQL. Legacy Vec adapters and filesystem read filtering retain their
existing fail-closed limits. This does not implement public uninstall, replace
ordinary v3 live Tool policy, remove transitive Chrono or resolve full CI.

R1251's first admitted manifest names `e6ca3f3f9` plus its exact pending workflow
and Authorization overlays. By final independent acceptance, the unchanged
workflow is committed as `4dcc6e852`; the fixture correction is the only later
test-source delta. The parent recorded for the final candidate is therefore
`4dcc6e852`, not a claim that the first compiler invocation ran after that commit.

Native macOS R1258 subsequently qualifies committed `eb388c346` through the same
four package caller sets: all 185 selected cases pass, including the eight real
dedicated PostgreSQL tests, with no failed or ignored cases. Strict
Authorization/Capabilities all-target/all-feature Clippy, independent Control
locked/offline metadata and the normal dependency-edge check pass. Linux's
unchanged dependency-boundary evidence is reused; no additional native
Architecture execution is counted. The ordinary optimized native programs
retain debug assertions, overflow checks and verified unwind sections.

Independent native acceptance verifies all 10,334 admitted source entries, 22
selected programs and 17 prior protected program copies. The manifest includes
the pending Composition runtime-clock files, but this batch does not compile
Composition or establish acceptance of those changes. Own PostgreSQL fixtures
and child groups settle before cleanup. The success notification is received
and its Screen session ends. Native evidence is retained under
`validation/pr3-authorization-clock-native-r1258/accepted.json`.

Before that native batch, only 2,033 single-link code-generation object files
from an old, fully linked Composition program are removed to recover capacity.
Its executable remains byte-identical; shared objects, libraries and validation
evidence remain intact. The concrete cleanup receipt is
`/private/tmp/pr3-closed-composition-objects-r1257.json`.

## Checked runtime Credential source eligibility

The existing Product Auth runtime selector, final source resolver and captured
task source use Host API's checked wall-clock conversion for Configured accounts
with finite access deadlines. An unavailable observation returns the existing
technical backend error before returning a secret source, rather than requesting
another Auth flow. One candidate-list decision retains one lazy observation;
non-expiring accounts need none. Raw account snapshots and original task
selections remain unchanged, and the Secret owner retains its independent final
lease/consume checks. No public Auth DTO, database schema or dependency changes.

Linux R1256 qualifies the exact pending candidate over parent `eb388c346`.
All 26 selected cases pass without failures or ignored cases: 22 actual runtime
Credential module cases and four existing connected requirement/source callers.
Three new regressions exercise unavailable-clock refusal and recovery, one
candidate-list observation, non-expiring accounts, final resolver refusal and
preservation of the original captured account after a newer selection publishes.
The connected cases use actual memory/filesystem Auth and Secrets owners and
dedicated native PostgreSQL requirement/claim callers. Strict Composition
all-target/all-feature Clippy with warnings denied passes. Exact-source rustfmt
uses the package's Rust 2024 edition and passes.

The freshly compiled Rust 1.98.0 library test program retains optimization level
1, debug information, debug assertions, overflow checks and verified ELF unwind
sections. Its retained SHA-256 is
`b895a5a411d11c2e3a280b4d0a344632b0c3ec06135a532ed8576eea3f4d0ba5`.
Independent post-run acceptance verifies all 10,334 admitted source entries,
bytes, modes and links, the unchanged qualified base, the retained program,
actual unique schedule and every test summary. No pre-existing executable
Composition program is present in that remote target at admission; the
preservation inventory is empty, not a reconstruction of historical binaries.
Own child groups and PostgreSQL fixtures end before temporary resources are
removed. The success notification is received and the Screen session ends.

Native target `validation/pr3-runtime-credential-clock-linux-r1256/accepted.json`
retains the independent receipt; test-host `evidence-r1256/` retains the exact
source manifest, runner, program, compiler/lint logs and fixture-end receipt.
This establishes Linux caller acceptance only. It does not claim a new macOS
Composition build, unavailable-clock PostgreSQL injection, public uninstall,
guided Auth retry, full CI success or removal of transitive Chrono.
