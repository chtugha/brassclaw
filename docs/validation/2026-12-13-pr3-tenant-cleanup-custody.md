# Tenant-wide credential cleanup foundation

The operator explicitly selected every ExtensionOwned account in the authenticated
tenant for uninstall cleanup. The internal Auth cleanup port now reads bounded
pages from that tenant's actual account partition and applies the existing
account-before-secret transaction and exact closure receipts under each account's
original scope. It removes only the target extension's grants from reusable,
shared and System accounts; other material, owners and tenants remain intact.

This is backend support, not automatic uninstall acceptance. The lifecycle still
needs durable Removing/original-operation custody, a publication fence and its
authenticated operator/client wiring. Unsupported backends fail closed. No actual
operator account or installed extension was removed during validation.

## Correctness changes

- Validate every selected page row's tenant, SQL account identity and indexed user
  before any page effect. Preserve the existing account-list page bound (100),
  without imposing a tenant-wide account ceiling.
- Return the enumeration connection before cleanup transactions, including pools
  with one connection. Use the existing transaction-client owner; acknowledge
  no-op commits without creating new account revisions.
- Discard an uncertain COMMIT connection before original readback. A historical
  closure receipt proves its original effect, not that a subsequently replaced
  account is currently revoked. Require current-account agreement before reporting
  that result; otherwise quarantine while preserving the newer material.
- Keep reports redacted and bounded. A quarantine requires reconciliation before
  the lifecycle owner may persist advancement of its page cursor.

## Validation

The qualified Apple build R979, job
`47d2be62-1a93-43d4-9fb4-b18cf9dd5b59`, collected the actual Composition
libtest and worker with complete source and artifact verification. Manifest
`e278358104f7db2f22daaaf0f83832e11e5f0838df1469d96a0e0464d6436895`;
libtest SHA-256
`efa46c017400b201a6e367beb9d84f9f075b6b76d7961592ba099c1fb8284a11`;
worker SHA-256
`550ec5fb6d50b1638a4687d06e08562e32df8c1b18ceedbafccae414e8c9c14e`.
The ordinary opt1/debug1 profile, assertions and overflow checks were retained.

R980 executed five affected real PostgreSQL cases: **5 passed, 0 failed, 0 ignored**.
The packet took 14.95 seconds and verified unchanged source, artifact bytes,
postmaster termination and all process groups after each case. Its local receipt
is `target/validation/pr3-tenant-cleanup-native-r980/result.json`.

| Actual case | Result |
| --- | --- |
| Original account/secret COMMIT with lost ACK and repeated receipt | Pass, 3.11 s |
| Rejected secret closure rolls back account and original handles | Pass, 2.05 s |
| Cross-tenant/SQL identity metadata refused before page effects; quarantine and reconciliation after closure refusal | Pass, 2.10 s |
| 101 owned accounts across users/agents/projects/threads/sessions; two actual pages; reusable/shared/System preservation; foreign tenant and other extension preservation; one-slot pool and real lost COMMIT ACK | Pass, 2.51 s |
| Held real COMMIT ACK, concurrent actual CAS replacement retaining the historical receipt, then wire loss; quarantine preserves replacement | Pass, 2.08 s |

Six unchanged filesystem regressions passed in R976 and are reused rather than
rerun: receipt persistence after restart, stable-owner boundaries, duplicate
identity refusal, complete account/session enumeration, pending-handle
reconciliation and replacement-generation preservation. Its two new PostgreSQL
fixture failures were missing requester-extension verification contexts; those
contexts were corrected without weakening Auth lookup policy and passed in R980.
System metadata inspection does not grant ordinary consumer access.

R983 strict production-library Clippy passed (19.29 s):
`cargo clippy --locked -p brassclaw_reborn_composition --features postgres,skills-db,test-support --lib -- -D warnings`.
The command used the canonical build lock and four jobs. Its source and HEAD
remained unchanged. Auth library tests and strict Auth Clippy had also passed R970.

The [R977 Linux build](https://github.com/chtugha/brassclaw/actions/runs/49258519594)
compiled the full default-profile library, but the diagnostic runner referenced
an unpublished local base and ran zero cases. This is infrastructure failure,
not Linux test acceptance. The
[R981 successor](https://github.com/chtugha/brassclaw/actions/runs/49265303532)
passed published-parent ancestry and eight exact-source-hash preflight, then
compiled the complete default-profile library in 22m52s. All five affected
PostgreSQL cleanup cases passed on Linux (4.68, 4.75, 4.44, 5.87 and 4.39 s).
The two additional unchanged original queue/L01 cases failed their deadlines
(10.16 and 34.40 s); this is a failed seven-case acceptance packet, not full green
CI. All seven process groups and private PostgreSQL instances settled, with
unchanged source and artifacts and no statement profiling. The separate
diagnostic history is not merged into the PR. Job `151569387333` retains the
actual program/worker and case logs in artifact `16740778732` (ZIP SHA-256
`da62349196d7852c741d61247a8d5b7d6d7030047c18d8c4448cc06ce3088003`).

## Separate current-reader regression

The complete a22 CI also exposed the unchanged aggregate-case completion timeout.
R984 executed that exact current native case with the qualified R979 program and
independently verified R825 model/oracle: **1 passed, 0 failed, 0 ignored**, 77.02 s,
all five aggregate scenarios, original deadlines/capacity/watchdog. Source and
artifacts remained unchanged and all temporary processes/PostgreSQL settled.
Receipt: `target/validation/pr3-aggregate-native-r984/result.json`; log SHA-256
`58cd13a2035b498612de36347c717ac96c048e64308e44968292554d7210f56c`.
This local pass does not close hosted Linux timing uncertainty or the separate
queue/L01 failures.

## Static test-only boundary correction

Fresh CI on `577aa78f9` found one panic-style call in the new account helper.
The file is already included only under `#[cfg(test)]` in `lib.rs`, but the
static checker does not follow external module declarations. An explicit inner
`#![cfg(test)]` now states that same boundary in the fixture itself; no production
call is exempted and the checker is unchanged. All 11 checker self-tests and the
whole-PR production panic scan passed locally after this correction. This
attribute changes no test body or runtime behavior; R980's native evidence is
reused. The original hosted failure remains attributable to job `151580767756`.

## Installation incarnation prerequisite

The reusable package/installation id cannot identify which installation an old
removal or Auth original selected. The existing installation owner now assigns a
non-nil UUID generation to new installations, retains it across activation and
manifest successors, and gives a genuine remove/reinstall a fresh generation.
The generation is a selector, never tenant or credential-cleanup authority.
This is persistence/lifecycle support for the existing operator-management path,
not a new runtime Recipe, Skill, Rust Tool or cleanup service.

V237 backfills existing PostgreSQL rows once without rewriting their config,
original user, version, creation time or prior migration history. Immutable
generation history survives current-row retention. Native guards reject changing
a live installation's generation/identity and reusing a retired generation.
The AFTER trigger retains the actual `ON CONFLICT` result, rather than a discarded
proposal, and precedes immediate foreign-key checks. Current readers validate
config identity against the physical row. Config writes omit the added field so
retained config readers keep their existing wire format.

The in-memory owner retains generation history for its lifetime. The filesystem
wrapper persists a newly bound legacy generation before returning the store and
keeps that current generation across reload. This is **not** a durable filesystem
removal journal or persistence of every deleted generation. Existing same-instance
rollback remains possible; final removal custody must separately prevent it after
irreversible credential effects. The explicit PostgreSQL manifest/installation
transaction reuses `TransactionClient`, recycling only after confirmed COMMIT.

### Native evidence

R1203 passed all 118 Extensions tests across five actual programs. After adding
the stale-generation-after-successor-deletion guard, R1204 passed the 25 affected
library/installation-contract cases. R1206 passed all 19 Registry adapter tests;
its subsequent Clippy command was refused before Cargo by the native disk floor.
R1207 passed strict Extensions/Registry all-targets Clippy after the documented
targeted compiler-cache cleanup. R1209 passed that same strict gate after the
transaction-custody correction. These are native compile/contract results, not
native Composition/PostgreSQL runtime acceptance. The production panic scanner
also accepts the exact eight product paths in private candidate `c07beedf4`.

### Linux qualification

The [R1202 packet](https://github.com/chtugha/brassclaw/actions/runs/49470857526)
compiled the actual Composition library, passed six of seven selected cases and
passed strict Composition library/test Clippy. The upgrade case failed at its
TRUNCATE assertion: PostgreSQL's foreign-key precheck returned `0A000` before the
immutable-history trigger could return `23514`. Later assertions in that case
were not reached. Extensions/Registry/architecture gates were skipped after the
failure and are not counted as passes. Every owned test process group and
temporary PostgreSQL instance settled.

The corrected [R1208 packet](https://github.com/chtugha/brassclaw/actions/runs/49476536163)
uses `TRUNCATE ... CASCADE` in its dedicated test database to exercise that trigger.
It also tests actual caller cancellation while a real COMMIT acknowledgement is
held: the one-slot pool must retire the original physical connection, allow
replacement readback of the committed generation, retain one original and recycle
a subsequent confirmed commit. Activation/reinstall callers and the previously
skipped contract, architecture and strict lint gates remain required. This packet
finishes successfully with **four actual PostgreSQL cases passed, zero failed,
zero ignored**, plus **137 Extensions/Registry tests** and **33 architecture
tests**, all passed. Both strict Extensions/Registry all-targets Clippy and
Composition library/test Clippy pass. All candidate inputs and actual program
bytes remain unchanged, and every owned test process group and temporary
PostgreSQL instance settles.

| Actual PostgreSQL case | Result |
| --- | --- |
| Tracked V236 upgrade, rerun stability, retired-generation/identity guards, immediate constraints and config-reader refusal | Pass, 2.58 s |
| Held COMMIT ACK, aborted actual caller, original physical backend disposal, one-slot replacement/readback and confirmed-commit recycling | Pass, 2.49 s |
| Original enabled packaged-manifest activation readback | Pass, 2.49 s |
| Same-identity reinstall and atomic manifest/installation pair | Pass, 2.46 s |

The private qualification head is `c07beedf4c983494bc6ce86611b8cbc489a4265c`,
based on public `52b4d8bd5a31922a2d745fefb5124dc7bd36d012`. Its eight product
source hashes match the Root candidate. The actual libtest SHA-256 is
`beef684dc49d8b8148755233df12d272a43081fbfe89c0f267bce997d6223204`,
with opt1/debug1, assertions and overflow checks and all seven ordinary selected
features retained. Its inventory is 1,576 library cases; only the four exact
selected cases are claimed as run here. The six unchanged R1202 passes retain
their earlier scope rather than being counted as new executions.

`target/validation/pr3-installation-generation-custody-linux-r1208/` retains the
verified report and compressed actual job log (247,102 logical bytes, SHA-256
`09024b7ffd97ea57fbd999b719b6c7e060778c58fc630e11e92dac017e75dc73`).
Job `152309386246` retains artifact `16851282105`, 196,032,842 bytes, with GitHub
digest `484cd240c821facb7484964a024b3bee3f28538c015b7530135b6498d3238ac9`;
the complete archive was not downloaded or independently rehashed. The private
workflow/helper are qualification-only and are not adopted into the public PR.
The Screen command exits zero; its final notification is accepted and received,
and the recorded session ends.

This prerequisite adds no authenticated automatic uninstall hook, durable Removing
journal, pending-Auth retirement or late-publication generation fence. Those remain
necessary before public removal can claim tenant-wide credential completion.

## Retained removal original and progress

The existing installation store now retains one removal original per selected
tenant/installation/generation. Its first transaction captures the complete
authenticated initiator scope and original installation, assigns a server-side
operation UUID and disables that incarnation. Repeated claims read this original
before inspecting the reusable current installation id. A different tenant or
unselected generation cannot claim it.

V238 protects original fields and monotone revision/cursor/phase progress.
Reactivation, restoration and a fresh reinstall remain blocked while Removing.
Finishing requires all declared owner confirmations and atomically tombstones the
same disabled incarnation. These confirmation inputs are persisted results of
the owning services, not Auth permission flags or public request-body fields.
The new methods perform no credential cleanup, issuer call or runtime dispatch.
Unsupported stores refuse before disabling/deleting anything; the filesystem
backend does not gain a removal journal from this change.

The existing retention sweep skips unfinished removal tombstones and can collect
settled ones. The original and retained generation survive collection, so an old
retry still returns its own result after deletion and same-id reinstall. A real
held-COMMIT test verifies physical connection disposal through the existing
`TransactionClient`, replacement with a one-slot pool and original readback.

### Native store contracts

R1212 passes **119 Extensions tests, zero failed/ignored**, including an actual
unsupported-backend call that leaves its installation unchanged. Strict
Extensions all-targets Clippy passes. The source remains unchanged across both
commands; five actual program identities, source hashes and the settled log are
retained in `target/validation/pr3-removal-original-native-r1212.json`.
These are native compile/contract checks, not native PostgreSQL acceptance.

### Linux actual callers

[Run 49482109272](https://github.com/chtugha/brassclaw/actions/runs/49482109272)
passes **six exact actual PostgreSQL cases, zero failed/ignored**. It also passes
**138 Extensions/Registry tests**, **33 architecture tests**, strict
Extensions/Registry all-targets Clippy and strict Composition library/test Clippy.
Every own test process group and temporary PostgreSQL instance settles. The ten
product source hashes match the publication candidate; actual source and program
bytes remain unchanged throughout the packet.

| Actual PostgreSQL case | Result |
| --- | --- |
| Original scope/selection, stale cursor refusal, actual unfinished/settled retention sweep, same-id reinstall and old retry | Pass, 2.60 s |
| Concurrent actual claims share one original and disabled installation | Pass, 2.49 s |
| Held COMMIT ACK, aborted actual claimant, physical backend retirement and replacement original readback | Pass, 2.45 s |
| Previous-schema generation upgrade/refusal with the tracked V238 successor | Pass, 2.40 s |
| Existing manifest/installation pair held-COMMIT connection retirement | Pass, 2.43 s |
| Existing same-identity reinstall and atomic pair | Pass, 2.42 s |

The private qualification head is `17c001ec84b2cb352a18589fff5d2b838735e0a0`,
based on public `03270665ecc8872711c6feb19a0c6857908a42f8`. The actual libtest
SHA-256 is `e14f87e48aa88218c381f008b6d4ae1dba5cc15a3d7743cb3a12a2c1f877de78`,
with opt1/debug1, assertions, overflow checks and the seven ordinary selected
features retained. Its 1,579-name library inventory is not a claim that every
library case ran in this six-case packet.

The verified report and compressed actual job log remain in
`target/validation/pr3-removal-original-linux-r1213/`: 249,398 logical log bytes,
SHA-256 `f0ad379dd43e840aa12d07536a4304767d7023cd168e6e1b9c1b059f2a3954fe`.
Job `152327887890` retains artifact `16854275346`, 196,462,111 bytes, with GitHub
digest `51a80de4009670e36317ffb6f4bb9da371728828ca65c2437bbd5ce6375c383b`.
The archive was not downloaded or independently rehashed. The qualification-only
workflow/helper are not adopted. The Screen command exits zero, its final message
is accepted and received, and the recorded session ends.

The store tests supply synthetic owner-confirmation inputs to exercise persistence;
they do not execute or qualify tenant Auth cleanup. Auth original retirement,
late-publication generation fencing and authenticated lifecycle/UI/CLI wiring
remain required before public automatic uninstall can finish through this journal.

## Initial manual Auth transaction custody

The existing native original manual-setup owner now uses the shared
`TransactionClient` for its atomic flow/interaction publication. Cancellation,
failure or an unacknowledged COMMIT retires the physical connection before
original readback. Only an acknowledged COMMIT returns it to the pool. The
request, stored formats, first expiry and immutable original identities remain
unchanged; this does not add installation-generation publication fencing.

[Run 49488030130](https://github.com/chtugha/brassclaw/actions/runs/49488030130)
passes **four actual PostgreSQL cases, zero failed/ignored**, plus **125 Auth
tests**, **33 architecture tests** and both strict Auth all-targets and Composition
library/test Clippy gates. The new held-COMMIT case aborts and joins only the
actual caller, observes peer closure and retirement of the original backend PID,
then confirms replacement with a one-slot pool. Retrying preserves the exact
original flow/interaction bytes and first expiry without account effects; a new
acknowledged setup recycles the replacement connection. Three affected existing
setup/readback/refusal cases also pass. All own test groups and temporary
PostgreSQL instances settle.

The exact two product files match private head
`553c0f7025efae4e5614298f0437e3be335e6d42`, based on checked local
`fb8772488e6bf9b548169a1ed9e16fedd4c81728`. Native exact-source rustfmt and
scoped whitespace review pass; no native Composition build is claimed for this
packet. The actual Linux program SHA-256 is
`baf824d7e30294629732903ee641f6851d366be54569d5387dd87e0c19d9e2ed`,
with opt1/debug1, assertions, overflow checks and the seven ordinary selected
features. Its 1,580-name inventory does not imply execution of the full library.

The verified report and compressed actual job log remain in
`target/validation/pr3-manual-commit-linux-r1214/`: 241,055 logical bytes,
SHA-256 `edac4064e6dbba28dca04bfa40e995c166f3f14962904fb913c3ea2d2bd90131`.
Job `152347496696` retains artifact `16855923001`, 196,794,599 bytes, with GitHub
digest `97564cb932b1a5277a5ca2abbe8d70adf1b7eac2ce71d77e948e940c1bf83468`.
The archive was not downloaded or independently rehashed. The qualification-only
workflow/helper are not adopted. The Screen command exits zero, its final message
is accepted and received, and its session ends in the recorded socket directory.

This establishes initial metadata-transaction custody only. Pending issuer/refresh
retirement, installation-generation fences and connected tenant-wide public
uninstall remain open as described above.

## Manual credential-publication transaction custody

The existing native manual-submit owner now uses the same `TransactionClient`
for all three actual publication/recovery COMMIT branches. A failed, cancelled
or unacknowledged transaction discards the physical connection; only an
acknowledged COMMIT recycles it. Original input matching, first expiry, flow,
interaction and credential-account identity remain unchanged.

[Run 49493890755](https://github.com/chtugha/brassclaw/actions/runs/49493890755)
passes **six actual PostgreSQL cases, zero failed/ignored**, and strict
Composition library/test Clippy. The new held-publication-COMMIT case aborts and
joins the actual caller after the server committed, observes peer closure and
retirement of its original backend PID, then recovers through a one-slot pool.
The identical original input returns the same completed flow and account; its
actual SecretStore material matches, and flow/interaction bytes, first expiry
and the single account remain unchanged. A new acknowledged setup recycles the
replacement connection. The changed shared initial-setup interruption case and
four existing lost-ACK, changed-input, occupied-output and independent concurrent
publication cases also pass. All own process groups and temporary PostgreSQL
instances settle. Unchanged Auth/architecture contracts and strict Auth Clippy
reuse the preceding R1214 evidence; this packet does not rerun them.

The exact two product files match private head
`8330797b20e21199338ac9edab7d2fac5aeff2e0`, based on checked local
`d20cb058b2f1dbbab57622e04a8d51328df8446e`. Native exact-source rustfmt and
scoped whitespace review pass; no native Composition build is claimed here.
The actual Linux program SHA-256 is
`6e17ffd35764f0128b4c85bb36f66eb2e39c670b1e3790335cb30c4c66cdd6f1`,
with opt1/debug1, assertions, overflow checks and the seven ordinary selected
features. Its 1,581-name inventory is not a full-library execution claim.

The verified report and compressed actual job log remain in
`target/validation/pr3-manual-submit-linux-r1215/`: 209,474 logical log bytes,
SHA-256 `2bac14e6cad5aafa6e952aa6911b43d282f950c3e3cd87a5f642cf60b2bb7ec2`.
Job `152366972750` retains artifact `16859860728`, 196,907,816 bytes, with GitHub
digest `dd46b973e63557e1c3b4fbd35c54743f4d52681f12b021161ab686407d201c52`.
The archive was not downloaded or independently rehashed. The qualification-only
workflow/helper are not adopted. The Screen command exits zero, its final message
is accepted and received, and its session ends in the recorded socket directory.

This confirms manual publication/readback custody, not installation-generation
publication fencing, pending issuer/refresh retirement or public automatic
uninstall. Those connected Auth/lifecycle obligations remain open.
