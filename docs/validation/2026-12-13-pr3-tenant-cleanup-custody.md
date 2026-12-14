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
