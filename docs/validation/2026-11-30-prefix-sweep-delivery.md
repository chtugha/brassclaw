# Complete ticket-bound Prefix sweep — 2026-11-30

The factory-wired `PgSweepValidatedComponentsBackend` previously truncated each
table to 1,000 rows, omitted the private-validator exclusion, silently discarded
negative prompt UIDs and read successive tables under different snapshots.
Its existing interface now returns every eligible row under one read-only
RepeatableRead transaction. The shared `TransactionClient` discards uncertain
connections and recycles only after acknowledged commit. Rendering happens
after releasing the connection. All table/column/class expressions remain
reviewed static SQL; ticket values remain bound parameters.

Public eligibility excludes the exact `05:validator` tag, including system rows;
it retains tenant and exact-scope/system visibility. Class/UID/UUID ordering is
stable, signed stored UIDs are preserved, and nil UUIDs or invalid class integer
conversion fail explicitly. Existing header/content/reference rendering and
trusted scope-ticket resolution are preserved. This legacy row sweep is data
delivery, not immutable component approval or a new catalogue-selection owner.

Two actual native PostgreSQL cases passed:

- Complete content and ordering beyond 1,000 rows, both dynamic Skill and static
  Catalogue classes, tied UIDs, negative/zero UIDs, distinct `05:validation`,
  system visibility, private/pending/foreign exclusions and nil-identity failure.
  All five trusted scope dimensions and unknown/expired/consumed tickets refuse
  the actual backend call. Source-like Unicode content remains literal data.
- A real lock on the second swept table lets the first query establish the
  snapshot. After observing its actual PostgreSQL blocker, another connection
  commits a Catalogue update before the lock is released. The sweep returns the
  original content, while direct readback confirms the changed content persisted.
  This proves coherent observation rather than relying on a sleep or fake backend.
  The test owns and aborts its child on interruption.

The accepted root test harness and actual compiler dependencies are recorded in
`target/validation/b1-prefix-sweep-build-20261130-r1/accepted.json`.
Source SHA256: `4d3be7ec1b27736be47a0ff6c7f6443cf0dab458fb4198f66e61ad53ed032e48`
(10,031 captured inputs). Harness SHA256:
`7e34014840fa8bb1c9d11d9565961e587e83beb815ca3c02ed8afc4b1312dead`.
Both real cases passed in 4.11 s; Engine/Composition production-feature all-target
Clippy with `-D warnings` passed. Selected formatting and whitespace passed.
No worker/model invocation or provider change was needed. Own PG instances
stopped normally, PID files were absent, final messages were received and every
owned Screen session ended. Two older finalized incremental sessions were
removed under the canonical lock after build completion, freeing 2,170,880,000
actual bytes while preserving current caches, executables and evidence.

Post-acceptance plan/status/receipt additions are unembedded navigation, not
changed product inputs. This does not regenerate stored finished Prefixes,
qualify model-specific designs, establish serving/cache activation, complete Q1
or approval, or close any Bob plan. Continue the Catalogue API audit in the
[consumer subplan](../plans/subplan_step_b1_04_catalogue_consumers_of_bob1.md).
