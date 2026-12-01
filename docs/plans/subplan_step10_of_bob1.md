# B1-04/B1-07/B1-09 — original-bound observation persistence

Status: scoped persistence/capacity repair accepted on 2026-12-01, including
steps 1, 2a and 2b and the shared storage-boundary matrix. See
[the connected acceptance and reader matrix](../validation/2026-12-01-original-observation-persistence.md).
Step 1 was accepted with seven real native cases and affected three-package
all-target strict lint on 2026-11-30. See
[the scoped receipt](../validation/2026-11-30-workflow-record-custody.md).
The component observation producer, V220 storage, captured/historical readers,
private settlement and automatic confirmation now pass their connected native
cases through subplans 11–17. The workflow exact/one-byte-over case also passes
on the retained r26 executable. This closes this bounded persistence repair;
complete class-Q1, phase Work, behavioral/human-Q2 producers and the parent Bob
plans remain open. Initial defect descriptions below are historical.
This repairs the existing structural/Source observation writers. It creates no
approval, full-Q1 check set, private phase, queue or execution service.

## Verified connected defects

- `pg_workflow_review::persist` uses a plain pooled transaction, including its
  COMMIT, without a store deadline or fresh bounded readback. An interrupted
  write must not return an uncertain connection to the pool.
- Structural `WorkflowReview::record` assigns a fresh random UUID even when
  reconstructed for the identical selected graph and native source facts. Its
  report is selected-variant inspection, not a task/candidate observation; these
  identical supporting facts can safely have one deterministic record identity.
  Behavioral records must retain their separate execution meaning.
- The structural Q1 writer has optional/unbounded I/O and a fixed eight-MiB
  branch. Source uses original limits and a live acknowledged store deadline.
- V102/V106 still contain fixed record-size constraints. Removing a Rust check
  alone cannot enable larger evidence. Historical fixed readers and actual SQL
  policy constraints need a connected successor before that capacity claim.

## 1. Complete supporting workflow-record custody

1. Keep `workflow-review-evidence/1`, existing historical rows and selected graph
   meaning intact. For newly constructed structural inspection records derive
   the UUID with the existing UUID-v5 API from an explicit versioned domain and
   the complete original selection plus report/success fields. Do not fabricate
   component identities, merge distinct behavior executions or relabel this as
   candidate Q1. Reconstructing identical structural facts must yield exact bytes.
2. Carry the existing resource-store settings source from the installed catalogue
   through `ReviewAdmissionSource::from_prepared` to persistence. Resolve one
   acknowledged store deadline per metadata write/readback operation. Do not add
   a validator timer setting or reset task execution budgets.
3. Use the existing custody-aware `TransactionClient` for write and read-only RR
   transactions. Recycle only after acknowledged COMMIT. Bound complete checkout,
   BEGIN, queries and COMMIT; after failure drop the write connection before
   bounded original readback. Read back all actual stored identity/selection/
   evidence fields. Never repeat an uncertain write or any native execution.
4. Preserve the exact retained record in error results. A missing/conflicting or
   unreadable original stays an error; no completion or approval is synthesized.
   Preserve explicit unresolved classification and normal private settlement.
5. Accept with actual PG and real inspected retained programs: identical
   reconstruction, real lost-COMMIT-ACK over one capacity-one proxy pool, clean
   re-checkout/new backend session, exact single-row recovery, rollback/retry and
   bounded failed reads. Reuse the existing native transport fault owner. Also
   exercise the ordinary structural private Work and Source callers; no fake
   parser, database, task or receipt establishes acceptance.

## 2. Connect captured evidence capacity and every reader

**2a implementation accepted — 2026-11-30:** V219, the actual captured structural
producer, complete escaped-JSON/wire preflight, carrier-first readback and the
separate bounded historical provisioning reader pass eight native cases and
three-package all-target strict lint. Real facts exceed the previous eight-MiB
limit, survive a later smaller live setting, reject incomplete/corrupt/smaller
carriers, recover lost ACKs and preserve a row actually written on V218. See
[the exact receipt](../validation/2026-11-30-workflow-captured-capacity.md).
Do not infer complete component-Q1 support. The final shared acceptance must
still exercise exact whole-record one-byte boundaries and escaped output for
both new writers; include those cases in 2b's connected build instead of claiming
they ran here or rebuilding the unchanged broad regression set just for them.


Implement two connected storage boundaries in sequence. **2a** is the actual
supporting workflow record: V106 table, its structural producer and exact
readback. New production structural records must use the real input capture;
legacy contained fixtures/behavior keep their old format and limits. **2b** is
the authored Q1 observation table/writer/verdict and its supported consumers.
Do not claim 2b from 2a. Each boundary needs its own real old/new and above-limit
acceptance; neither one enables full Q1 or opens authored approval.

1. Inventory the exact V102/V106 constraints, V200–V218 writers/readers and
   current migration head before allocating a successor. Preserve immutable old
   bytes, IDs, format meanings and applicable historical decoding bounds.
2. Reuse the captured `RetainedPreparation` carrier and existing revision/original
   policy readers for new observation records. The real sealed input capture or
   inspected program supplies limits; current defaults and caller JSON cannot.
   Bind/check the complete carrier/hash before decoding a large record.
3. Update SQL persistence constraints and all affected policy/readback/verdict/
   inspection readers together. New capacity must be conditional on the actual
   authenticated original; old records do not acquire a fictitious policy. Do
   not simply drop all SQL bounds or reinterpret a Source result as full Q1.
4. Remove the eight-MiB structural fallback only with that connected producer/
   storage/reader cutover. Use acknowledged limits for complete escaped JSON and
   checked PG request/response framing before allocation. Technical protocol
   representation bounds remain; truncation and hidden replacement caps do not.
5. Accept real above-old-limit originals, exact boundaries, escaped text,
   settings changes after capture, old/new restoration, malformed policy and
   conflicting/lost write acknowledgement. No native replay or authored approval.

### 2b connected implementation order (current source inventory)

**Required connected repair — 2026-11-30:** the real large Source observation
exposes a fixed eight-MiB private native-settlement guard after persistence.
Execute [subplan 11](subplan_step11_of_bob1.md) before accepting 2b. Keep the
large native case and its failed receipt; the compatibility batch passed 22
cases, but does not establish above-limit terminal completion.

1. Both actual authored observation callers must pass their existing
   `ValidatorInputCapture.preparation()` and acknowledged store source. The
   structural callback has both already; `InventoryReviewSource` must retain
   the actual qualified capture alongside its existing optional persistence
   source. Contained nonpersisting installation fixtures do not acquire a
   fictitious live policy. Eliminate the optional/unbounded deadline branch.
2. Allocate the next free migration after V219. Add nullable canonical
   Preparation bytes/hash to V102; leave old rows NULL/NULL, unchanged. Preserve
   the twelve-field authored observation envelope and original submission/
   selection/task identity. New captured capacity is only for actual authored
   `q1` observations with `q1_qualification=false`, not behavior/Q2/approval.
   Old records keep eight-MiB SQL semantics. No alteration of applied migrations.
3. Pre-count the complete borrowed report/envelope before serializing; enforce
   original whole-value and actual supported PG framing before allocation.
   Compare a stored original's small header/carrier and exact byte lengths
   before fetching bytes; bind that carrier to the actual retained Work capture.
   A conflicting carrier or payload is an error, not permission to write/replay.
4. Update `pg_validator_q1_verdict` to authenticate bounded carrier/lengths
   against delivered original Preparation before full decode. Historical NULL
   records remain bounded and keep their old decoding/settlement meaning.
   Preserve same subject, selected validator, actual native task and delivery.
5. Inventory every V102 reader with `rg --no-ignore`: association review,
   installation subjects/parser completion, structural association records,
   bootstrap evidence and shipped R1, Pure approval, original observation
   readback and settlement verdict. Existing legacy/closed S consumers retain
   their exact scopes and bounds and must reject unsupported captured authored
   profiles before copying oversized records. Do not reinterpret them as S or
   enlarge their approval scope. Reuse existing bounded R1 framing separately.
6. Accept actual native observer-produced large diagnostics and real previous-
   schema originals; no fabricated `ObservedSubjectValidatorChecks`. Include
   workflow and component whole-record exact/one-byte-over cases with actual
   acknowledged limits, escaped text and original readback after a settings
   change. Cover real COMMIT-ACK loss/rollback and bounded locked metadata for
   both production writers. Reuse unchanged broad regression receipts, rerun
   affected native callers and strict lint once for the coherent source batch.

## 3. Record and continue

Run one coherent reviewed build per completed connected slice and affected strict
lint with the actual production features. Keep failures and exact source/native
artifacts; do not repeat unrelated accepted work. Record accepted custody and
capacity scopes separately. Neither slice closes full class Q1, review phases,
behavior/human Q2, authored approval or a Bob plan. Continue their existing owners
after this required persistence repair.
