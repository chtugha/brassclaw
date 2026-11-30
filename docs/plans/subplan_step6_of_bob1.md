# B1 consumer step 6 — Catalogue store responsibility repair

Status: completed and accepted with ten real native cases and both default and
production all-target strict lint, 2026-11-30. See
[the actual acceptance](../validation/2026-11-30-catalogue-store-successors.md).
This contributes
to step 6 of the existing Catalogue consumer subplan. Complete this connected
slice before continuing required-rule/phase work. No new catalogue, authoring
service, model workflow, approval authority or public execution interface.

## Verified replacement map

| Old store surface | Actual use and complete replacement |
| --- | --- |
| Full 29-field `PgExtensionCatalogue`, SELECT/decoder, `get`, `list_all`, `fetch_validated` | No production typed-row consumer except seed name lookup reading `id`. Operator detail already uses `PgSettingsListingService::get`/`to_jsonb(t)` with tenant authority, retaining pending/private and every actual column. The actual UI list still has a silent 500-row cutoff: repair it in its existing shared owner before accepting retirement of the duplicates. Preserve its existing non-rejected eligibility; rejected detail remains addressable. Actual public Runtime retrieval and Prefix sweep now have accepted native complete/public/scoped readers. Retain all SQL columns, original revisions and actual Settings/delivery contracts. |
| `get_by_name` | Both canonical seed owners need only the scoped UUID. Replace with explicitly named `find_id_by_name`, identical exact four-part scope/name semantics and `Option<Uuid>`; update both actual seed call sites. This lookup is installation metadata, never task-time latest selection. |
| Bare `insert`, constructor-only `create_and_submit` | Only old test setup calls them. Product Catalogue creation already goes through `queued_review_submission::create` -> `create_and_submit_review`, with original revision/submission/queue binding in one guarded transaction and original readback. Retire the unbound production alternatives; move their test claims to the real producer, not a new error stub or test-only copy of the old writer. |
| `update_validation_status`, `pop_validator_tag` | No production caller; status-only approval is not the immutable B1 target. Retire them. Do not connect a new graduation or approval shortcut. Tests create deliberate delivery fixtures at their actual owner and real authored rows through the sealed producer. |
| `insert_installation_projection`, `insert_on`, `NewPgExtensionCatalogue` | Needed by canonical seeding and original authoring. Preserve complete constructor fields and existing metadata/provenance boundaries; a source label alone grants no approval. No DB column removal or record rewrite. |
| `append_child_component_ids` | Both canonical seed owners really use the existing incremental projection. Preserve deterministic/idempotent set union and scope; use the actual affected-row count to report a missing/nonmatching target rather than silent success. Empty append remains an idempotent no-op. This is not permission to mutate immutable revisions. |

The Sempai sink's constructor-only writers are Recipe/PythonCode, not Catalogue.
Correct the stale store documentation and the adjacent false cross-reference;
do not delete those other actual callers or pretend their separate B1/B3 migration
is complete. Bootstrap canonical/upgrades and authored overrides remain with
their existing owners; this change does not introduce a source-label trust rule.

## Exact implementation order

1. Remove the module-wide dead-code suppression only with the complete mapping
   above applied. Keep useful code at its true implementation. Do not replace it
   with public visibility, fake consumers, warning allows, unconditional errors
   or `cfg(test)` copies to hide missing product work.
2. Retain the real original writer and immutable inputs. Its Skills-dependent
   authoring API/imports/error variant use the existing `skills-db` gate, matching
   the actual producer and optional dependency, not a new approval mode. Keep the
   canonical installation/UUID lookup/append SQL under existing `postgres`.
3. Update both seed callers to the UUID projection without changing canonical
   component bytes, scope/name predicates, authored metadata or retained pins.
   Preserve the complete constructor and insertion statement. Improve append's
   missing-target reporting without adding policy or permission.
4. Replace mirrored SELECT-column/tag-literal tests and tests of retired APIs
   with real owner acceptance. Keep historical receipts intact. Update the
   old combined pending-label regression to its still-live Recipe/PythonCode
   scope; retain their assertions. Catalogue coverage moves to the actual sealed
   producer below, never disappears or becomes skipped.
   Remove the shared Settings list's hidden `LIMIT 500` and add UUID tie-breaking;
   its response has no pagination contract that would justify silently omitting
   rows. Preserve tenant authority, current non-rejected list eligibility and
   full rejected/pending/private detail. Prove all identities/order beyond the
   former boundary, same-tenant operator visibility, foreign-tenant refusal and
   no lost metadata through that real owner. Do not invent another list service,
   settings cap or pagination protocol. Its decoder also currently drops rows
   on type errors and fabricates empty tags: make decoding fallible instead.
   Preserve the actual signed BIGINT UID in the existing summary DTO; positive
   JSON numbers stay unchanged, negative UIDs must not wrap into huge unsigned
   values. Check all actual DTO constructors/consumers and native wire output.
5. Native canonical-constructor test belongs within `builtin_bootstrap` so it
   can reuse the actual private packaged constructor without widening visibility
   or duplicating definitions. Verify real projection/lookup, all scope axes,
   deterministic repeated append and missing/foreign target refusal. Inspect full
   metadata through the existing Settings service. Assert no fabricated review
   or component approval from the legacy metadata projection.
6. Native Catalogue authoring tests call `queued_review_submission::create`
   with a real complete `ReviewSubmissionDraft` and captured existing SubmissionIo.
   Verify pending/private administrative inspection and all original constructor
   fields, immutable submission linkage, and a caller's system label failing to
   select installation provenance. Verify real queue-trigger rejection with an
   independent sequence proving the trigger fired; confirm row/submission/queue
   rollback, then retry the same original after removing that fault. Assert one
   original, one queue row and no approval/activation, including idempotent repeat.
   Never substitute a behavior simulation or preapproved fixture.
7. Compile once for the connected source change with actual production features.
   Run the new dedicated PG cases, the retained legacy Recipe/PythonCode pending
   regression, and the affected real class-23 private Work/startup case with the
   existing pinned offline fixtures/companion worker. Reuse unaffected delivery
   and shared connection-custody results; no repeated shipped Q1 at installation.
   Run affected strict lint including the ordinary default feature configuration
   where the removed suppression previously concealed unused APIs. Check exact
   selectors, source/artifact identity and orderly PG/Screen completion.
8. Record actual scope in the consumer/parent/B1/B2/status records and changelog,
   commit only accepted owned files, then continue B1. This cleanup neither
   supplies full required-rule qualification, authored behavior or Q2 nor closes
   any Bob plan. Preserve unsupported dependency-blocked work explicitly.
