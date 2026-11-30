# Actual public component delivery — 2026-11-30

Runtime's `PgRetrievalLookup` uses Engine `PostgresSource`, rather than the
separately accepted Catalogue store lists. Its actual consumer UNION, UUID,
name and batch readers now exclude the exact private `05:validator` tag even
on system-labelled rows. Tenant and exact-scope/system visibility, requested
consumer tags and complete unbudgeted delivery remain intact. `05:validation`
is distinct and remains deliverable. Equal class/UID ordering uses UUID ties.

UUID lookup checks the requested class. Batch lookup retains paired UUID/class
arrays, rejecting crossed pairs in shared tables; duplicate requests do not
duplicate rows. One fallible decoder rejects invalid/nil identities instead of
silently fabricating nil. The compatibility Recipe reader rejects a private,
nonvalidated or missing matched Recipe before parsing/IBS. Existing callers
also check complete dependency coverage. Failures propagate to their existing
owner; this creates no direct Tier-2 path or new repair/approval service.

Four previously Docker-optional integration suites now use the existing owned
native PostgreSQL lifecycle. Initialization fails rather than counting a skip
as success. Fixtures test data delivery and compatibility metadata, not approved
v3 execution. Old Recipe fixtures needed explicit public tags/validated status
and correct text-to-JSONB parameter typing. No approval is manufactured.

| Actual acceptance | Result |
| --- | --- |
| Four production-feature integration executables | Built, retained and hashed |
| Catalogue delivery, >1,000 rows, disabled budget, fields/order/scopes/tags | 3 passed |
| UUID/name/shared-class/crossed-pair/duplicate/invalid-identity readers | 8 passed |
| Existing Recipe compatibility and matched-unavailable boundary | 10 passed |
| PythonCode delivery | 2 passed |
| Engine/Composition all-target Clippy, `postgres,skills-db`, `-D warnings` | Passed |
| Selected Rust formatting / whitespace | Passed |

Accepted source: `target/validation/b1-delivery-build-20261130-r3/accepted.json`.
The source manifest contains 10,028 inputs, SHA256
`d4e2da0cf448abbcb8641e37943158e4a06d826e5c62f34ef88218775e2044f3`.
It records actual compiler dependencies, four executable hashes and exact native
and strict result hashes. All 23 cases ran on that source; no passing-case reuse
was needed. Native servers stopped through their existing orderly owner; no
postmaster PID files remained. Final messages were received and all owned
Screen sessions ended.

Failed runs remain recorded: the old String/JSONB fixture mismatch, a helper
module-name lint and the subsequent pre-Cargo disk gate. Both source defects
were corrected without suppression. Under the canonical Cargo lock, only eight
older finalized incremental sessions were removed, preserving the latest session
of every profile, executables and evidence; actual free space increased by
2,580,480,000 bytes. No source, database or required artifact was removed.

The plan/status additions after acceptance are unembedded navigation/evidence;
product/test/changelog bytes match the accepted manifest. Administrative
pending/private inspection and immutable original/review readers retain their
separate contract. Prefix sweep completeness/private exclusion and Catalogue
store API cleanup remain the next ordered slices in the consumer subplan.
This acceptance establishes neither general component approval, complete Q1,
activation, hosted CI success nor completion of any Bob plan.
