# B1-04 / B2 retained-reader contribution — real delivery consumers

Status: reader steps 1–4 and prefix step 5 accepted, 2026-11-30; store step 6 remains open.
See [the real native/strict receipt](../validation/2026-11-30-public-component-delivery.md).
The actual ticket/snapshot Prefix cases and strict lint also pass; see
[the Prefix receipt](../validation/2026-11-30-prefix-sweep-delivery.md).
Continue after
the accepted Catalogue structural/private-Work subplan. This extends the existing
Engine retrieval, prefix backend and original authoring owners; no new catalogue,
approval service, VM, matcher or workflow loop.

## Actual inventory and constraints

- `runtime.rs` wires `PgRetrievalLookup` over Engine `PostgresSource`. Its consumer
  UNION, explicit-ID, name and batched-ID readers now enforce the documented
  `05:validator` exclusion. The Recipe-variant compatibility reader rejects an
  unavailable/private row before parsing/IBS. Data lookup is not component
  approval or execution authority.
- The explicit-ID reader now checks its requested class; the batch preserves
  each UUID/class pair even in shared tables. Name lookup retains its class
  check. All these readers reuse a fallible UUID decoder without a nil fallback.
- `factory.rs` wires `PgSweepValidatedComponentsBackend`; its static table sweep
  now reads all eligible public rows under one guarded read-only snapshot, with
  UUID tie-breaking and no silent cutoff. This is an accepted real producer,
  unlike the separately accepted Catalogue store list slice alone.
- The existing Settings listing/detail owner intentionally serves administrative
  pending/private inspection with tenant authorization; preserve that contract.
  Original subject/revision/snapshot readers serve private review and retained
  execution and must not acquire a public-delivery filter.
- `PgExtensionCatalogueStore` has an old blanket dead-code allowance and legacy
  mutation/queue methods. Real current authoring uses
  `queued_review_submission` -> `create_and_submit_review`; bootstrap uses its
  installation projection/get-by-name/append operations. Inspect each real caller
  before retiring a duplicate or completing missing support. Do not manufacture
  consumers, delete valid retained support or replace functionality with an error
  stub. The Sempai sink's legacy Recipe/PythonCode paths are separate open B1/B3
  custody work, not proof of a Catalogue caller.

## Ordered connected work

1. Repair the actual Engine public delivery readers together. Add the exact
   private-tag exclusion in SQL, including system-labelled rows; preserve tenant,
   exact caller scope/system visibility, explicit consumer-tag membership and
   `None` as complete unbudgeted retrieval. Preserve distinct `05:validation`
   metadata; do not rename tags. Add UUID tie-breaking to existing sort keys.
2. Enforce requested UUID/class pairs in explicit-ID and batched lookup using
   the existing static class/table mapping and bound SQL parameters. Do not
   implement independent `ANY(ids)`/`ANY(classes)` predicates that admit crossed
   pairs. Preserve duplicate-request behavior and missing-row semantics. Reuse
   one fallible row decoder; impossible malformed UUID text is an integrity
   error, never a fabricated nil identity. Keep public method signatures stable.
3. Gate the already-matched Recipe compatibility reader before metadata/IBS
   processing. A missing, nonvalidated or private match remains an Engine error,
   never broad retrieval or a successful empty workflow. Use the existing
   tenant-anchored public visibility consistently. Do not alter the global Monty
   matcher/repair owner: its successful durable repair handoff must still precede
   query-NoMatch/Tier2, with original effect custody and no replay.
4. Accept this reader slice with real dedicated native PG, not optional Docker
   skips: more than the former Catalogue boundary under disabled token budgets;
   complete ordered identities; public/private/pending rows, distinct validator
   metadata tag, system visibility and tenant isolation; wrong class in a shared
   table, crossed batch pairs and duplicate requests. Exercise consumer, ID,
   name, batch and actual matched-unavailable classification through their real
   APIs. Fixtures' status labels test retrieval only and grant no approval.
   Run affected-feature strict lint; reuse unchanged Monty/approval evidence.
5. Then repair the existing prefix sweep: no per-table silent cutoff, the same
   public-delivery exclusion and deterministic UUID tie-breaking. Read the full
   sweep in one read-only RepeatableRead transaction through the existing guarded
   connection owner, releasing it only after an acknowledged commit. Preserve
   stored signed prompt UIDs instead of silently discarding negative values;
   reject corrupt UUID/class identities explicitly, without inventing caps.
   Keep legitimate
   full-original/model-context bounds and exact ticket/scope validation; do not
   replace truncation with an invented cap or change accepted prefix/design bytes.
   Test its real scoped-ticket/backend path with enough rows, private and foreign
   rows, complete content and authorization failures. Prove snapshot consistency
   with a real database lock/interleaved update, not an in-memory simulation.
   Preserve separately owned
   semantic generation/target formatting and immutable historical generations.
6. Complete the Catalogue store consumer/dead-code audit against the actual
   current Settings/detail, retrieval, bootstrap, original-authoring and approval
   owners. Remove only proven superseded duplicate APIs when their real complete
   successor and applicable tests are connected. Preserve original fields and
   historical bytes at their actual owner. Finish genuinely needed missing
   consumers before removing the blanket allowance; do not add replacement
   suppressions. Record exact supersession or unfinished responsibility for each
   old API so a later agent cannot delete required half-finished v3 support.
7. Update B1/B2 and the Catalogue parent/status records with actual receipts.
   Reader correctness does not qualify all components, full Q1, authored behavior
   or human Q2. Continue those real producers/phase/verdict owners afterward.

Implement and accept the connected reader slice before the prefix and store
cleanup slices. This is one shared implementation contribution, not a duplicate
B2 reader design or a change to the future v3.5/v3.51 priority.
