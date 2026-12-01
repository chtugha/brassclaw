# B1 — bound native original verification without losing physical custody

Scoped repair accepted on 2026-12-01, including the controlled journal
follow-through and real cancellation/shutdown cases below. This does not close
general historical metadata recovery, full Q1, authored approval or B1. Resume
subplan 17 and the named parent plans. This file is intentionally retained under docs/plans;
the repository subplan ignore rule requires an explicit reviewed force-add.

## Verified scope

`NativeInventoryObservation::verify` checks real executor fingerprints, then
performs a plain pool checkout and SELECT of the native invocation original.
Ordinary `InventoryReviewSource` awaits it without a technical storage deadline.
The installation consumer wraps it in its actual `io::bounded_for`; the independent
qualification consumer has its own contained lifecycle. All three use the same
verifier. Never create a second verifier or infer storage errors from strings.

1. Reinspect all three actual constructors/callers, their storage settings and
   lifecycle owners. Use `rg --no-ignore` over the entire Composition source, not
   only the declaration file. Preserve existing controlled qualification and
   installation-transfer scopes; ordinary startup runs no test workflow.
2. Make every native-original read use an explicit actual acknowledged storage
   policy source. Ordinary work uses Catalogue's existing source. Controlled
   qualification uses its real configured/captured source and revision. Remove
   an absent/unbounded policy branch by carrying the actual existing context;
   never add a default timeout, assume a new API or borrow a live unrelated VM.
3. Capture the policy once at acceptance. Bound checkout, backend identity,
   read-only transaction, original query and acknowledged COMMIT together.
   Keep pure fingerprint checks outside held connections where possible. Do
   not retime the accepted exchange after a settings update or reset task time.
4. Reuse the existing PG TransactionRetirement and retained review-metadata
   custody. Register before checkout, capture actual PID/backend_start before
   SQL, detach uncertain connections, issue the existing endpoint/TLS-correct
   CancelRequest and require physical retirement proof before reporting cleanup.
   A closed socket, dropped future or successful second checkout is insufficient.
5. Connect ownership to the actual existing runtime/controlled owner so a caller
   cancellation cannot drop the only retirement handle. Its normal reconciliation
   and shutdown must join abandoned exchanges after actual SQL callers end.
   Do not add a queue, workflow loop, VM, timer setting or fire-and-forget task.
   Inspect TransactionRetirement's cached failed join: a failed first observer
   currently remains an error even if the original backend later disappears.
   Add later bounded read-only acknowledgement of that same retained PID/start
   identity through the existing owner. Do not retry application SQL, native
   execution, unknown writes or the original workflow. Initial timeout/failure
   stays in history; a later observation has its own explicit policy/receipt.
   Prove this with a real failed observation/transport response followed by
   physical server disappearance and same-pool recovery. A dropped client or
   unrelated fresh PID alone cannot establish that the original ended.
6. Preserve independent active exchanges. The current confirmation registry's
   strict `recover` reports active caller scopes as unresolved; do not make a
   healthy unrelated native read pause every new review. Separate cleanup of
   abandoned scopes from strict full shutdown acknowledgement in that same
   existing owner. Never remove an active pre-checkout lease or claim it joined.
   Unknown original write readback must reconcile its own physical exchange,
   rather than treating another active caller as proof for that original.
7. Preserve typed `NativeInventoryError` distinctions and source errors. Ordinary
   deadline/storage loss fails the same Work using subplan 15's explicit Monty
   finish path; it creates no negative candidate verdict or approval. Controlled
   qualification keeps its bounded build/error contract. Invalid fingerprints,
   subject/native identity or records remain invalid, not storage availability.
8. Add a passive test gate immediately before the real original read, after the
   actual parser/journal answer exists. A dedicated PG test holds the actual
   table/read boundary, then releases this gate. No replacement native answer,
   fake pool, canned Source result or forged task/receipt. Assert the real
   storage deadline, actual cancelled backend identity, a clean capacity-one
   checkout, one original native invocation, failed Work and no confirmation.
9. Exercise caller cancellation before checkout and during SQL plus normal
   shutdown while that exact exchange is owned. Use existing acknowledgement
   budgets/watchdogs, never new arbitrary sleeps or caps. Release only this test's
   locks, stop only its own PG normally, then verify resource/process exit.
10. Prove a distinct Source Work completes on the same global root after the
    failed read; immutable old task settings and invocation counts survive.
    Exercise controlled installation/qualification originals and the existing
    confirmation timeout/drop regression through their actual consumers.
11. Review all feature/manifest bindings, run strict typing/lint before the next
    expensive linked test build, then connected native cases. Record exact scope
    and reuse unchanged evidence. Resume the next transfer-size repair and the
    open subplans 14/12/11/10; full class Q1 and authored approval remain open.

## Additional verified lifecycle constraints (2026-12-01 r16 source inspection)

- `ServiceOwner` explicitly drains every actual host callback before returning
  `ServiceExit`; its callback is not the waiting worker's future. Runtime currently
  closes `confirmation_io` BEFORE requesting/joining the global owner. Native
  original reads on that service therefore require moving the strict final IO
  acknowledgement after the global service join. Worker join alone is insufficient.
  Preserve settings/private-intent cleanup order unless actual callers require a
  separately justified move; always attempt every cleanup after prior errors.
- `confirm_original_with_source` currently invokes registry-wide strict `recover`
  after any failed exchange. Its own exchange already calls `joined`. Distinguish
  an operation failure with confirmed physical retirement from an unresolved
  retirement. Only the former permits same-original readback; never use another
  active exchange's state as acknowledgement. No repeat confirmation write.
- Actual helper consumers: `InventoryReviewSource` (live Catalogue plus explicit
  test constructor), `QualificationSource` (proof_context.storage, contained
  development observer), `InstallationSource` (context.storage, controlled old
  observation path). Require explicit context at all four constructors, including
  `InventoryReviewRequest` in python_structure_review_tests.rs. The ordinary
  shipped transfer branch invokes no native observation.
- The original retirement job retains its first result in `RetirementJob.result`.
  A subsequent read-only physical-identity acknowledgement must keep that result,
  serialize concurrent observers and never reacquire/replay the original client
  or SQL. Reuse its original captured budget or an explicit acknowledged later
  policy, not a local fallback. Absence of the original PID/start remains unresolved.

## Connected implementation checkpoint — not yet accepted

The three real consumers and the explicit test constructor now supply their
actual storage source and existing metadata custody. `validator_native_original.rs`
contains the one bounded journal read; fingerprints and candidate semantics remain
in the inventory verifier. The operation includes checkout, original backend
identity, read-only snapshot, query and acknowledged commit. No absent/default
storage branch remains in the Source constructor. Controlled observers drain
their own registered exchanges after their contained service has joined; runtime
strict drain follows its actual global-service join.

The existing PG retirement owner now supports a later explicitly budgeted
read-only PID/start acknowledgement. It preserves the first failed job result.
Normal reconciliation skips active scopes; strict recovery/shutdown retains them.
Confirmation readback follows only its own acknowledged physical exchange, never
another active caller. Combined native operation/retirement/cleanup errors retain
their actual causes. Controlled qualification identities include the new reader
and its transitive custody/retirement code; old manifests are not rewritten.

Three new real-PG cases cover a held native-original read across an acknowledged
settings reduction and a distinct same-root follow-up; cancelled checkout/SQL and
an actual refused observer connection followed by restored connectivity; and
runtime shutdown owning an abandoned genuine journal read. They use actual
parser originals and invocation counts. The passive gate only pauses an existing
read after its native answer; it replaces no result or verdict. Existing native
confirmation cancellation/ACK tests remain required. Strict feature checks,
compilation and these connected native cases are still pending; this checkpoint
does not certify full B1, old-installation cutover or general authored approval.

The first strict check exposed two transitive `Context` constructors in
`bootstrap_pure_workflow.rs` and `bootstrap_function_workflow.rs`. Both execute
the existing contained observation path and now get their own operation's
metadata custody, rather than borrowing a previously closed base context.
The complete installation -> Pure -> Function module tree was reinspected;
its three context constructors and the separate parser qualifier are wired.
No linked build or native acceptance ran after this failed preliminary check.

## Connected r22 acceptance — 2026-12-01

The subsequent five-package full-feature all-target Clippy gate passed with
warnings denied, and the worker plus Composition/Engine/Skills test programs
compiled from unchanged captured inputs. Eight real PostgreSQL cases passed:
accepted original deadline and a distinct same-root follow-up; shutdown owning
an abandoned original read; confirmation ACK loss and Source observation
rollback/readback; complete large native diagnostics; controlled positive and
negative development qualification; and fresh/repeated installation transferring
shipped validation without running qualification. The separate Modal Apple CLI
product/worker build also passed and its collected CLI returned its version on
the Mac. These are scoped receipts, not complete B1 or authored activation.

The ninth case, cancellation and later physical acknowledgement, failed in its
test preparation: PostgreSQL rejects disallowing connections to the current
database. Its own temporary server stopped normally. The test now discovers an
actual separate connectable database on that same dedicated server and uses the
existing shared connection-policy pool for the administrative operation. It
restores connection acceptance before assertions and closes that administrative
pool; original session identity, native invocation count and observer-failure
assertions remain unchanged. No production code changes for this correction.
Only its required test rebuild and failed native case remain pending. Do not
close this subplan before that connected result exists or repeat the unchanged
eight successful cases merely because this test-only preparation changed.

The corrected cancellation case subsequently passed in r23 (one real test,
25.786 seconds), after the full-feature strict gate and required test build.
Its original failure remains retained. This closes that fixture correction.

## Controlled journal follow-through — required before closing this repair

Source review found a second actual native-journal read in the controlled
installation observer immediately after `NativeInventoryObservation::verify`.
It currently uses the older deadline wrapper and plain connection custody.
A dropped SQL future therefore does not establish physical backend retirement.

1. Reuse the same `native_original` snapshot/registration/retirement function for
   this journal projection. Keep two closed SQL projections in that owner;
   callers may not supply arbitrary SQL or a new connection policy. Capture one
   actual storage policy for each exchange, including checkout and commit.
2. Preserve all original journal fields, serialization, single-invocation,
   checksum, phase, attempt and data-bound checks. Read the actual run invocation
   count in the same SQL snapshot/projection, replacing the former second round
   trip. Share the journal decoder with the historical transaction reader.
   Historical readback stays in its caller's coherent snapshot; never replace it
   with latest definitions or a separate live read.
3. Use the existing controlled `Context.native_io`, already drained after the
   actual contained service joins. Do not copy native answers unnecessarily into
   ordinary callers, create an observer task or change candidate semantics.
4. Exercise both projections through the actual shared reader on genuine Source
   journal rows. Cover cancelled checkout/SQL and physical retirement; exercise
   shutdown with an abandoned controlled projection. Retain the accepted ordinary
   deadline and same-root evidence, and run the changed controlled positive and
   negative consumers plus relevant strict feature gates.
5. Bind the changed owner in the existing qualification identities (the native
   reader is already included transitively). Record the exact scope. This does
   not certify every historical metadata transaction or general authored Q1;
   those remain in the parent B1 recovery/phase owners. Resume transfer preflight
   repair 17 after this connected change is accepted.

The controlled journal now uses that same bounded snapshot and retained physical
custody. Its actual run count and complete projection are read in one SQL
statement; the historical caller uses the same closed SQL and decoder in its
existing snapshot. Checksums inspect borrowed row strings before copying the
retained journal once. No original format or candidate checks changed. The real
cancellation fixture now exercises both projections before checkout and during
SQL; the shutdown case runs each projection against its own genuine completed
Source. Strict checking, linking and changed-consumer acceptance are pending.

## Accepted follow-through — r24, 2026-12-01

The final five-package full-feature all-target Clippy gate passed with warnings
denied (113.693 seconds). The worker and Composition/Engine/Skills test programs
compiled with matching captured inputs. The independent Modal Apple CLI/worker
product build completed and its exact artifacts were collected and verified.

Five real PostgreSQL cases passed on the final source: original accepted deadline
and same-root follow-up (31.855 seconds); cancelled checkout/SQL for both closed
projections plus real observer failure and later acknowledgement (27.000 seconds);
shutdown owning each abandoned projection in separate actual Source fixtures
(56.818 seconds); controlled positive qualification and original readback
(258.674 seconds); and controlled negative rules without publication (37.463
seconds). No native result was replaced or execution retried. Every fixture
confirmed orderly PostgreSQL cleanup; all final notices were actually received
and all owned Screen sessions ended. Earlier unchanged large-diagnostic,
confirmation ACK/rollback and installation-transfer receipts retain their scopes.

Local receipts: `target/validation/b1-component-observation-strict-20261201-r24/`,
`target/validation/b1-component-observation-build-20261201-r24/` and the five
`b1-component-observation-accept-20261130-*-r24` directories. The historical date
in the latter directory names is not the execution date. Modal original job:
`5a9f1a82-6423-44f9-bf55-99466f054566`. This closes the specified shared-reader
and controlled-projection repair only. Continue with the distinct transfer-size
preflight repair; do not broaden these results into complete B1/B2/B3 support.
