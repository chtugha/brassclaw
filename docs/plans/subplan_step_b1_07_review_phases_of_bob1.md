# B1-07 — retain subsequent review phases under the same original subject

Status: passive storage/reader/encoder slice accepted with seven real native
cases and affected all-target strict lint, 2026-11-29. See
[the scoped receipt](../validation/2026-11-29-passive-review-phases.md).
Steps 2–4 and the full-Q1/authored activation gate remain open.
This implements the explicit Source/full-Q1 gap in B1-07, with the existing B2
selection reader and B3 private Work owner. It creates no queue, VM, workflow
loop, approval service or replacement submission. Scope is incremental but
connected: finish each real storage/execution slice before its acceptance; keep
the full-Q1/authored approval gate closed until the required checks and trusted
behavior/Q2 producers actually exist. A passive phase record is not that gate.

## Verified current constraints

- Before V218, V150 gave `reborn_component_validator_selections` the primary key
  `submission_id`; V218 now adds phase identity without rewriting it. `/1` is passive historical preparation, `/2` qualified Pure
  Source, `/3` qualified joint function Source. Their current readers and bytes
  retain these meanings. `review_selection_store::verify` is the shared passive
  checker; Engine authenticates actual typed execution/coverage separately.
- `private_task_catalogue` uses the original submission UUID as both validator
  Work and run ID. `PrivateOriginalRef::ValidatorStructural` carries that original
  submission/checksum. The current Work uniqueness and SQL origin/definition
  checks assume a single original validator. Do not simply change the UUID.
- V208 gives review confirmations a submission-only primary key. The reconciler
  excludes a request once its original confirmation exists. Merely allowing a
  second selection would therefore neither schedule nor confirm a second phase.
- V211 keeps exact `(submission_id, checksum)` foreign keys into both selection
  and confirmation, and requires the original Pure Source Work ID to equal the
  submission ID. Preserve those historical keys/bytes and original-only joins.
- V202 uses `(submission_id, validator_selection_checksum)` as a run natural key.
  That is not a general identity for distinct execution attempts/phases. The
  existing evidence-ID derivation must remain unchanged for historical records;
  subsequent records must bind their actual phase/Work/run/attempt/execution.
- `RetainedPreparation`, `preparation_value_limits` and
  `read_original_preparation` already own captured policy decoding. The latter
  reads the small policy carrier before the large original. Reuse that pattern
  for a later phase's actual acknowledged policy, not current defaults or the
  first phase's unrelated decoding limit.
- `ReviewAdmissionSource` is the legacy zero-Tool structural source.
  `QualifiedSourceReview` owns the existing Source-prerequisite path. Neither
  establishes complete required-rule, behavioral or human approval. A new passive
  scope must never fall through to either execution path as if it were qualified.

## 1. Implement passive phase selection and migrate all existing readers

1. Recheck the live migration inventory immediately before allocation. V217 is
   currently last; allocate V218 only if still free. Do not edit applied SQL.
2. Extend the existing selection table with a closed `phase` discriminator.
   Existing rows/default inserts use `original`, preserving their exact stored
   bytes/checksum and Source/legacy meaning. The new key is `(submission_id,
   phase)`. Keep V211's unique `(submission_id,checksum)` and its foreign keys;
   do not rewrite old Pure Case references. A later Q1 preparation cannot occupy
   the original slot or reuse an original row's bytes as a second phase.
3. Add an explicitly versioned **passive** `component-validator-selection/4`:
   exact fields `format`, `scope`, `phase`, `submission_id`, `subject_checksum`,
   `candidate`, `validator_selection_bytes`, `validator_selection_checksum`,
   `preparation_bytes`, `preparation_checksum`. Scope is
   `phase-preparation-only`, phase is `q1`. It retains a proposed exact graph,
   never claims that graph is qualified full Q1. Old formats reject all new
   fields and may occupy only `original`; Source qualifications are not accepted
   as phase `/4` authority. Reject missing, null, extra and duplicate fields.
4. Restore `/4`'s bounded canonical policy carrier in the same transaction before
   parsing its complete selection. Authenticate header/hash correspondence and
   derive limits through the existing `RetainedPreparation` owner. SQL may
   project that numeric carrier; avoid an unbounded initial Rust parse, guessed
   legacy cap, current-default substitution or silently truncated original.
5. Extend the existing checked `RetainedValidatorSelection` with explicit phase
   and optional phase-preparation accessors. Keep one shared inner manifest/
   revision-closure verifier. Add an Engine encoder for the new passive envelope
   from the actual inspected programme and original subject. Count complete
   escaping/size with existing JSON owners before allocating; retain typed data.
   Exact joint subjects remain joint; historical `/1` must not acquire that scope.
6. Keep existing `retain_in_transaction`, `read_in_transaction` and
   `read_preparation_in_transaction` explicitly original-only. Add deliberate
   phase-aware operations, not an ambiguous latest reader. Existing Source and
   legacy producers use the old original-only route. Different bytes at the same
   original/phase conflict; identical retries recover exact bytes without effects.
7. Audit every SQL/Rust reader of the table, including the latest active versions
   of functions installed by V207/V209/V211/V213. Original Work/case/confirmation
   paths explicitly select `original` or their exact checksum. Multiple phases
   must never make an old scalar read ambiguous or admit a phase through an old
   branch. Replace successor SQL functions explicitly after reviewing their whole
   bodies; do not patch `pg_get_functiondef` text or weaken closed-field checks.
8. Accept this slice with actual PostgreSQL: retain a real original Source and a
   separate passive Q1 preparation for its unchanged subject, including joint
   coverage, then restore both exactly. Check same-phase idempotency/conflict,
   changed subject/partner/graph/preparation, duplicate/unknown fields, captured
   settings changes and V211 historical FK/case preservation. Show that the
   existing original reader/admission still consumes only its original and that
   passive phase data grants no Q1, dispatch or approval. Do not label a structural
   test graph a qualified full-Q1 workflow just to obtain a positive test.

## 2. Connect genuine phase Work and settlement without replay

1. Add the explicit new versioned private-original/domain variant in existing
   Turns/Composition owners. Retain original submission/checksum, phase and exact
   phase-selection checksum. Existing variant bytes and Work/run IDs remain
   unchanged. Derive the new Work/run identity once, deterministically in its
   owning domain, with an explicit versioned hash domain and standard UUID
   construction; never reuse the Source Work ID. UUIDs supply correlation, not
   authority. Check the actual UUID API/features before adding code.
2. Extend Work uniqueness/SQL triggers together with origin, private definition,
   admission, terminal and delivery readers. Bind every new Work to its original
   phase selection and captured preparation. Preserve old exact-bytes branches,
   original context, actor and attempt/effect custody. No sibling can confirm,
   cancel, settle or deliver for another phase. Uncertain COMMIT uses bounded
   original readback and custody-aware connections; never create replacement Work.
3. Extend confirmations with an explicit phase key while keeping V211's old
   exact-reference uniqueness. New bytes bind phase, actual Work/run/attempt,
   selected check set, original subject, observed results and settled delivery.
   Old confirmation bytes remain original structural/source observations with
   Q1/Q2/activation false. Update native SQL linkage and Rust checked readers
   together; a successful transport does not become a passing review.
4. Update the existing reconciler's actual discovery/cursor/inspection/action
   contract. Discover a subsequent phase only from a retained exact phase record
   whose real prerequisites succeeded. Missing selection/qualification defers
   without phantom Work. A previous Source confirmation cannot hide later Work,
   and discovering later Work cannot replay Source or borrow its completion.
   Release snapshot connections before bounded actions. Preserve capacity/settings
   provenance, original-instance scope and cancellation/unknown outcomes.
5. Update the existing operator projection and review inspection to distinguish
   original Source, later preparation, actual execution and confirmed verdict.
   Preserve exact-view checksum binding. Do not expose an approve action for a
   preparation or source-only result, and do not invent a public chat/Tier-2 query
   for this private ResultOnly work.

## 3. Supply qualified full Q1 and real approval producers

1. Complete B1-03/B1-04's required-rule manifest and actual class/export mappings
   before a phase can be admitted as full Q1. Reuse canonical checker/collector/
   aggregate/receipt constructors and qualify their actual bytes independently
   before shipping. Preserve source, class-specific binding/contract inspection
   and meaningful actual behavior as separate facts. Candidate flags, empty case
   lists, constant success bodies and Source proof relabeling cannot fill a gap.
2. Prepare the full graph through the existing coherent catalogue/IBS owner and
   consume the passive `/4` selection plus independently authenticated exact
   workflow/check-set/worker qualification. Do not relax legacy zero-Tool or Source
   admission to accept it. The existing general review source owns its connected
   full coverage/typed Tools support; no parallel runner or Rust workflow.
3. Connect existing behavioral/Pure Case owners under the unchanged subject and
   original phase. Required successful observations must cover actual selected
   exports and the independently specified valid/invalid/boundary matrix. Complete
   a missing real producer before activating its reader; do not write an
   Unavailable/default/stub success path. Semantic/human review remains real Q2.
4. Extend the existing evidence writer and V202 index for new phase/execution
   identity without reinterpreting old rows or natural keys. Construct a settled
   verdict only after verified native terminal/accounting delivery. Same original
   writes are idempotent; distinct executions never share invented evidence IDs.
5. Connect B1-06/B1-08's authenticated exact-view Q2 and immutable approval/link/
   queue CAS atomically through their existing owner. Remove the authored guard
   only when full Q1, behavior, exact human evidence and all product consumers
   actually pass. Install/start continues to transfer exact shipped validation;
   it never runs these authored/development fixtures.

## 4. Connected acceptance and completion

Use one coherent native artifact per implementation slice, actual PG and the
existing global Monty/ordinary private callers. Cover Source delivered -> distinct
phase pending -> full exact qualified execution -> actual verdict -> exact human
decision, with original Source bytes/work/effects unchanged. Include cancellation,
stale attempts, ambiguous/lost ACK, competing claimant, settings changes, restart,
old/new artifact selection and completed-negative versus incomplete outcomes.
No qualified graph means a bounded closed outcome, never manufactured success.
Retain nonempty counts, exact feature/source/artifact receipts and failures.

Only the full connected sequence closes this subplan/B1-07. Storage acceptance
alone is explicitly a prerequisite checkpoint. Continue the remaining B1 steps
and the B2/B3 owning handoffs after each bounded package; no stop after commit.
