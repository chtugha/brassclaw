# B1 support 47 — complete retained-intent publication without per-row round trips

Status: connected implementation and scoped acceptance complete (R432/R433,
R434/R435; unchanged Engine R421/R425 evidence reused). Parent is subplan 27.
No full B1/CI claim.

## Observed boundary

R409 reproduces the 9000-template activation HTTP503 before COMMIT. R412 proves
a quadratic fresh-statistics routing join. Its correlated aggregate correction
passes R414 lint and R415 compilation, actual R416 catalogue publication and
R417 MCP consumers, but R416's 9000-template activation still fails. R419 repeats
that remaining failure alone: the transaction spends its last observed interval
in individual intent inserts and routing verification, then rolls back before
the unchanged 2000-ms store deadline. Zero activation/intent rows persist.

Before this correction, the shared retained seeder sent one prepared/extended
query per example. Its
two production callers are authored catalogue publication and the installed
canonical reply owner. The independent single-row learning seeder shares the
same column/upsert contract; its source/score semantics must remain unchanged.

## Connected implementation

1. Reuse shared INSERT columns and conflict-update clauses. Publish the exact
   selected instruction's rows through typed arrays and one prepared statement
   per invocation. Keep scope, class, score, source, review flag, step link and
   canonical plain/template anchor derivation unchanged. No Recipe workflow or
   new Rust Tool is introduced.
2. Collapse identical array rows within each SQL batch before ON CONFLICT, so
   repeated aliases cannot update the same key twice in one statement. Preserve
   existing IDs/scores and the retained owner's `source='seeded'` protection.
   Keep separate instruction/variant calls in their existing order.
3. Bound each complete request using the existing PostgreSQL wire-capacity
   owner, actual UTF-8/NULL array payload lengths and checked arithmetic.
   Split whole rows at that physical representation boundary; never truncate,
   add a logical count cap, borrow today's preparation defaults or raise a
   deadline. Return an explicit capacity error if one row cannot fit.
4. Preserve transaction ownership, cancellation/uncertain-COMMIT retirement,
   original activation identity and rollback. Empty input remains a no-op.
   Both production callers propagate an error instead of committing a prefix.

## Required acceptance

Review all types, actual tokio-postgres slice/array encoding, callers and the
full diff before compilation. Use actual SQL/schema checks for the batch and
its protected-row/duplicate behavior. Extend the existing native regression
with an actual retained duplicate-alias instruction in a rolled-back fixture,
then retain all 9000 persisted rows, all-class checksum/corruption/missing-row
checks, four ordinary replies and the stable global root. Run affected lint,
the actual cross-built native worker and the existing publication/MCP consumers
with at most two own native PostgreSQL groups. Keep failed intermediate receipts
as failed. Close this support slice only after its real acceptance passes, then
resume subplan 27 and B1 → B2 → B3.

R420 checks the actual extracted batch/single-row SQL with inferred parameter
types against the real V028/V054/V076 schema. Duplicate aliases, UTF-8/NULL
anchors, protected operator ID/source/score, unchanged single-row upsert and
all 9000 unique persisted rows pass; the large INSERT takes 193.361 ms. Its own
temporary server stops normally and is removed after confirmed process exit.
This establishes SQL semantics/cost only; Rust compilation, wire-boundary unit
checks and actual native catalogue/MCP acceptance were still required at R420.

## Runtime-scope plan correction (R430/R431)

R421 lint, R422 actual compilation and R425's two wire-boundary tests pass.
R423 passes duplicate/operator protection and complete authored publication;
R424 passes the complete MCP consumer. Its 9000-template activation still fails
before COMMIT; that failed result is retained. The R430 real-schema probe with
actual runtime scope keys exposes why the earlier short-key probe was insufficient:
the correlated aggregate chooses the component index 9000 times, rejecting 8999
rows each time (custom 6114.874 ms, generic 6125.852 ms). This is still quadratic.

Read eligible physical rows once for the exact scope and deduplicated selected
component IDs. Match exact component/link/text anchors in the existing Rust
qualification owner, reject every corrupt canonical class, retain all sorted
classes, and produce the unchanged checksum document. Ignore unselected variants
and NULL step links as the former SQL equality did. No statistics dependency,
planner switches, arbitrary row cap, deadline increase or weaker proof is added.
R431's real-schema, actual-scope single-read plan returns all 9000 rows in
1.150/1.063 ms without ANALYZE. Full Rust/native acceptance was pending at R431;
the final completion below records its subsequent actual result.

## Scoped completion

The full R434 9000-template native case and ordinary publication consumer pass;
R435 complete MCP passes concurrently, all with clean owned PostgreSQL. Final
R432 lint and R433 compilation/collection pass. Retained Engine wire tests and
consumer lint apply unchanged. See [the complete receipt](../validation/2026-12-04-retained-intent-publication-routing.md).
This closes support47 only; continue the authentic transcript fixtures and
remaining CI clusters in27, then complete profile20/phase19 and B1 -> B2 -> B3.
