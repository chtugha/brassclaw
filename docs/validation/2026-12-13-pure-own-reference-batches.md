# Exact Pure own-reference batch resolution

Reviewed parent: `a367ca62cc11d1ede94f23e489abc21031f5e476`.
Scope: B1's existing exact-original reader prerequisite for B2-03 batch consumption.

The existing single-original resolver now delegates to the same internal batch
core. It borrows passive references, refuses conflicting complete references for
one approval ID, and retains distinct approval IDs/revisions even for one UUID.
Index requests use the existing PostgreSQL wire owner's finite batch bound,
with no new operational graph quota. Each returned identity/count is checked.
Every distinct original still passes the same strict native Q1, human decision
and own-record verifier, then complete root/approval/subject digest equality.
No partial result escapes on failure. GET may reuse its already checked facts
only for a single distinct original. Returned opaque facts belong to the exact
transaction; no mutable global approval cache, write or execution is introduced.

Callers must admit complete selections under their captured limits and supply
their coherent metadata transaction. This helper does not establish selected
occurrence/export coverage, dependency compatibility, workflow approval, active
generation CAS, Tool permission or ordinary `/3` publication. Index lookup is
batched; full evidence reads still occur through B1 once per distinct original.
They are not claimed to be one aggregate SQL query.

R729 local validation, full source and logs independently verified:

| Check | Result | Seconds | Log SHA-256 |
| --- | --- | --- | --- |
| Composition `postgres,skills-db,test-support`, all-target Clippy `-D warnings` | pass | 145.879 | `29373beb6867006d44fb4544636cddd55c56e087d6505ca53f0103c4b5bdfeb0` |
| Architecture | 33 passed, 0 failed, 0 ignored | 1.900 | `12785d56ce90995ec16f2ff51841fb90ae09714c2aaf6de0d93153aa8c09076a` |

Parallel R730 compiled the actual Apple Composition lib-test artifact, job
`ba9abf64-7c68-4cd0-aa82-32560dbb59f1`, App `ap-ncLeH97zZrCRcCiHD8OR2U`, image
`im-qm70mVr4NTtFZgxk748qWZ`, in 1962.223 seconds. Manifest:
`c4434ef791f7d1a65c670b8b3c9701eedf8cf9b6eeafb5b259f5b7515ed97e87`.
Verified collection and independent complete-source/artifact checks passed:

- Lib-test: 435477424 bytes, `2ea1bf408f4285e56387f40e9ff3d225af5f6c90bac176a4211690fbffa7d1a8`.
- Worker: 70097088 bytes, `c827cbbe7470c429e7a6ac04aee56e7dca9d68cf83198a2cbd825fef64cf68d7`.
- Embedded pgvector: 73918 bytes, `6ddd1e53b324ac961d63e930329e959ee99ea89ad1018f68f6b2fb43b4ad0280`.

R728 consumed those exact artifacts with dedicated temporary PostgreSQL instances:

| Actual native case | Result | Seconds | Log SHA-256 |
| --- | --- | --- | --- |
| Genuine authored v1/v2 upgrade plus original batches | 1 passed, 0 failed, 0 ignored | 107.357 | `cca70ef81703b733a327c824c4a5837430578567ca221f93586dbd867f20b88d` |
| Existing exact human-decision/GET/ACK/history/restart regression | 1 passed, 0 failed, 0 ignored | 91.614 | `3c16ff95fe75731182af6e3212c586911fc13e15539aabe2ca0ed784702ffeab` |

The new fixture uses genuine Source/plan/Cases/Factory/Q1/human-owner decisions:
two approved v1 originals and one approved successor v2. It repeats references
in reverse order, checks all three opaque roots/digests/exports, and refuses a
missing ID and a conflicting subject digest without returning partial facts.
Empty selection remains empty. All checks repeat after restart with unchanged
Q1/Case counts. The small native set exercises one actual index batch; it does
not claim a near-protocol-capacity allocation or multi-chunk stress test.
Controlled fixture notes do not claim real human semantic judgment.

R726 failed on an overly public signature containing a crate-private owner;
visibility/delegation were corrected without a lint exception. Its obsolete
R727 App was stopped and reconciled as `provider_stopped`, compiler outcome
unknown. Neither failed batch supplies acceptance. R729/R728 finals were accepted
and actually received; all exact Screen sessions ended. R730 exited 0, but its
automatic final was not delivered: the technical cache-approval tool remained
pending beyond its 600-second notification deadline. At the first safe return,
status/log/notification records and socket closure were checked. No resend,
replacement turn or queue was used.

R731 retired exactly four audited superseded R719 nonexecutable query/graph cache
files under global/session locks, no compiler/open-file checks and exact file
identities. Latest R729 sessions and accepted artifacts were retained. Actual
cleanup occurred after R730 collection; physical free gain was 1460969472 bytes.
R728 preflight measured 27548512256 free bytes against a 24510719591-byte floor
plus 3000000000 fixture bytes. Later samples remained above the floor; this is
not a continuous peak measurement. Both owned PostgreSQL/postmaster/process and
worker sets were empty after their orderly fixture cleanup.

Detailed evidence remains under `target/validation/b1-pure-own-batch-*`, with the
reviewed-source record `b1-pure-own-batch-reviewed-source-20261212.json`.
Broader profiles, shipped overrides, selected graph compatibility, connected
B2 carriage/publication, B3 and whole Bob gates remain open.
