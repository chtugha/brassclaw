# Retained intent publication and routing with a large catalogue

Source: `codex/b1-catalogue-qualified-phase`, based on
`f44cb952b896c49f35489170cc18e1bf50a8dd23`. Supporting subplans 27/47.
Scoped acceptance complete — 2026-12-04. Final required cases passed; earlier
failed/unknown results retain their original meaning.
Scope: exact physical intent publication/routing and actual catalogue/MCP
consumers. No full Q1, Bob-plan, hosted-CI or Main-publication claim.

## Connected correction

Immediately after seeding, absent PostgreSQL statistics let routing joins scan
all component rows for each requested anchor. The final correction reads the
eligible physical routes once for the exact four-part scope and deduplicated
selected component IDs. The existing qualification owner matches exact
component/link/text keys in a BTreeMap, validates every canonical class's flag
and nullable anchors, and sorts all observed classes into the unchanged checksum
document. Missing canonical rows still refuse qualification. Unselected links,
NULL links and unrelated aliases remain excluded, as in the original SQL.

The retained seeder also replaced one extended query per alias with one prepared
statement and typed, physically bounded batches. Actual UTF-8/NULL array payload
lengths and checked arithmetic use the existing PostgreSQL wire-capacity owner.
Whole rows continue in subsequent batches; no logical count cap or truncation
is added. Unrepresentable rows and failed metadata-vector reservations return explicit PublicationCapacity.
Empty input remains a no-op. Canonical anchor derivation is reused unchanged.

Identical aliases are folded before ON CONFLICT so one statement cannot update
one key twice. Existing IDs/scores and operator-owned routing metadata remain
protected. Separate instruction/variant calls keep their existing order. The
single-row learning seeder shares the same INSERT/conflict clauses and keeps
its original overwrite semantics. No approval, selection, migration, activation
identity, deadline, COMMIT/cancellation custody or retry behavior changed.

## Diagnosis and preserved intermediate failures

R408/R409 reproduced HTTP503 before COMMIT: zero activation/intent rows,
unchanged stored/runtime generations and clean own PostgreSQL shutdown. R411's
actual SQL after ANALYZE ran in 8.311/19.928 ms. R412 omitted ANALYZE as in real
publication: custom/generic plans rejected 80,991,000 row pairs and took
4892.460/4851.252 ms, exceeding the unchanged 2000-ms store deadline.

R413's selected correlated aggregate took 18.979/18.984 ms without ANALYZE;
all 9000 complete ordinal/class/verdict rows agreed. The alternative class-probe
candidate failed both 20-second SQL limits and was rejected. Its diagnostic
process returned zero after cleanup, but the result's aggregate `passed` is
false; no blanket candidate acceptance is claimed.

R414/R415 lint/build and R416 publication/R417 MCP pass on the query-only
correction. R416's 9000-template activation still fails (36.972935458 s, log
`6576310df777e5caa2d0863435983f2f0cea727125dab3b43fc424d06ee04d4a`),
including a new isolated R419 reproduction. They remain failed, not reclassified
as successes. Both reach the remaining serial inserts/routing interval before
rollback, motivating the connected retained-seeder correction.

## Validation evidence

- R420: actual extracted seeder SQL with inferred parameter types and real
  V028/V054/V076 constraints. Duplicate aliases, UTF-8/NULL anchors, protected
  operator ID/source/score, unchanged single-row upsert and 9000 persisted unique
  rows pass. Large INSERT: 193.361 ms. This is SQL evidence, not Rust acceptance.
  Result: `target/validation/b1-large-catalogue-sql-20261204-r420/result.json`.
- R421: six selected packages, all targets, `postgres,skills-db,test-support`,
  `-D warnings`; passes in 171.600815708 s. Log SHA-256
  `5f3f7aaf97df3bc780d6fe41fe95863defb077e5fd0c77be17f9d317c5670b39`.
- R425: actual compiled Engine protocol-boundary/overflow tests; two passed,
  zero failed/ignored, 36.953219916 s. Log SHA-256
  `552df9566a9c62e5cad4ba0607d74314d50f015d2a098bbbfbeec2cfa7e096da`.
  Independently retained native executable SHA-256
  `c056e531074c2c6d3a8cc3b00a071293f06eaf6889a8484a4cd8ff5c17a51ec3`.
- R422 build passed (1199.440741972 s); job
  `8befa0aa-26c6-4b00-8a28-6ca2baf415e3`, manifest
  `1d4b1b440ef4d9ca4f5fe550c04c0fa276935c452c961d7bf0358c52207752f3`.
  R423 duplicate/operator rollback and complete publication pass, but its large
  activation still fails (31.985203709 s), log
  `a4c5674b811ccf8e51079224621884675abb18e0749cde6df992f380b50404a2`.
  Publication: 43.397033418 s, log
  `101551488685e16c9a23a60d1c061501ad69e429f51b46145f623aa4e4092b72`.
  R424 MCP passes in 58.084782542 s, log
  `729e9352b4df92b414aff51a50efb76dde55b71a8a5bf22d0a45ee28df414886`.
  This intermediate package remains failed overall.
- R430 repeats the real-schema plan probe with actual runtime scope strings,
  instead of the earlier short diagnostic strings. The correlated query chooses
  scope_component_idx 9000 times, discarding 8999 rows each time. It takes
  6114.874/6125.852 ms under custom/generic planning, explaining why the earlier
  short-scope cost proof did not predict native success. A zero diagnostic exit
  reports successful measurement, not an acceptable production duration.
- R431: final single-read SQL shape on that real schema/scope returns all 9000
  rows in 1.150/1.063 ms without ANALYZE. No planner switches or new index,
  timeout increase, arbitrary cap or weaker checksum are added to production.
- R432 final Composition all-target strict lint passes in 180.849056917 s;
  log SHA-256 `785d85ad3b1cb838d5ffc0451c62ec81d55f304991cb9ab35143bbe9df1004cb`.
- R433 actual cross-build and verified collection passed in 844.109042134 s.
  Job `b4e9fc80-a874-4a16-8a14-f89fa53a7187`, manifest
  `b4742cbdc924789632eb95afb792b5a6fe8eb74b53d4a47eee2d646e80a3fa22`,
  image `im-qm70mVr4NTtFZgxk748qWZ`, Rust 1.98.1, Apple arm64 test profile.
  Native libtest SHA-256
  `2780ab804026f2fe7550f4090f932435f9209b9442b1f33fc6c798f31a8f97f1`;
  ordinary worker
  `1d17b1e4eaf416b3e1a3c8aa115caab99d77129cb09a96ea6967ce4e7aea762e`.
- R434: actual `native_catalogue_matching_retains_more_than_eight_thousand_templates`
  passes, 35.705241707 s, one passed/zero failed/ignored. All-class checksum,
  corrupt/missing refusal, unselected/NULL-link exclusions, actual duplicate and
  operator protection, 9000 persisted templates, four ordinary replies and stable
  global root all execute. Log
  `2be1184650c3f4a0a2717f09126e1b5cf8acd271f84e48babf4cfa89ec887267`.
  The full `native_authored_catalogue_activates_validated_usage_without_revalidation`
  also passes, 43.221300792 s, log
  `c709005d18b584173ff4c01d1a1c34077e50072eb4dbe40889fa2955534a3d55`.
- R435: `native_mcp_exchange_retains_exact_live_parent_surface` passes,
  61.952105291 s, one passed/zero failed/ignored, log
  `996779043d1ca1b13adc2f5bb7e21d80a0b084e502ed79c0db938bf2585dd7ca`.

The native groups run concurrently with at most two own temporary PostgreSQL
instances. Both complete cleanly with no remaining owned postmaster or process.
Final source/artifact/log hashes were independently checked in the post-run
`accepted.json` under R434. Engine's source descriptor is unchanged from the
six-package R421 lint and R425 wire-boundary tests; that evidence is reused.

All native cases use ordinary workers and dedicated temporary PostgreSQL,
release them normally and confirm process exit before deleting owned resources.
Controller and unit source/artifact identities are authenticated before/after
execution. Build exit, actual selected tests, final notification receipt and
Screen exit are separate checks. Full manifests, required final binaries, runners and logs
remain in the existing Modal jobs and `target/validation` owners.

Necessary disk cleanup removes only audited superseded/unused development
compiler state and obsolete failed test copies; accepted final binaries,
normal workers, runtime artifacts, source, logs/receipts and all locks remain.
R425's exact executable is independently retained on SSDE after its optional
compiler state is retired. No current source is copied/restored for validation.

Remaining subplan27 CI fixtures, complete Q1/behavior/Q2, B1 and all Bob plans
remain open. Continue them after this accepted bounded support slice.

R436 retired the completed optional R421 lint cache and obsolete R415/R422
intermediate libtests after complete failure receipts, confirmed own-PG exit,
closed-file and hash/inode checks. All workers, runtime artifacts, source,
manifests/results/logs, current R432 metadata and final accepted binaries remain.
Freed 2,222,014,464 bytes; this housekeeping proves no product behavior.
