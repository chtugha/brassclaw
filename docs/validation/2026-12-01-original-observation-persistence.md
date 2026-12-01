# Original observation persistence — scoped acceptance, 2026-12-01

This closes [subplan 10](../plans/subplan_step10_of_bob1.md)'s supporting workflow
and actual component-observation persistence/capacity repair, including the
connected private settlement and confirmation defects in subplans 11–17. It
does not establish complete required class checks, qualified phase Work,
behavioral/human Q2, authored approval, or completion of any Bob plan.

## Connected producers and readers

| Existing owner | Accepted boundary / preserved scope |
| --- | --- |
| `pg_workflow_review` / V219 | Actual captured structural inspection writer; deterministic original, complete escaped envelope and wire accounting, bounded write/readback and exact carrier-first restoration. Historical behavior and NULL-profile records retain their original meaning. |
| `pg_validator_q1_evidence` / V220 | Actual sealed structural/Source observation; original subject, selection, task, complete diagnostics and captured Preparation retained together. Whole-envelope counting precedes copying; original readback checks carrier/hash/length before body. Metadata persistence is not full Q1. |
| `pg_validator_q1_verdict` | Delivered native original and matching subject/selection/task required. Captured carrier must equal that Work's Preparation before payload decode. Historical NULL rows retain their historical bounds. |
| `review_evidence_store`, association review and installation-subject readers | Header-first historical reader rejects unsupported captured profiles before fetching large bodies. Existing association readers check all requested headers first. Missing evidence and unsupported evidence are distinct failures; neither authorizes requalification. |
| `bootstrap_evidence`, reply qualification and historical `pg_retained_q1` association records | Existing legacy readers/writers remain separately scoped. They cannot reinterpret captured authored observations as controlled shipped approval. Their original limits remain historical contracts. This repair does not claim lifecycle modernization of every legacy transaction. |
| `bootstrap_shipped_r1_policy` | Existing independently framed shipped profile retains its own bounded prefix/carrier reader. It refuses incompatible captured observation profiles rather than copying them or changing provenance. |
| `pg_pure_component_approval` | Checks headers before bulk legacy evidence reads; authored activation stays closed until genuine complete Q1, behavior and exact human Q2 are connected. |
| Private admission, terminal, delivery and confirmation | Actual original Preparation governs new private outcomes; historical NULL profiles remain distinct. Complete stored JSONB/report/terminal/delivery is checked before COMMIT. Native delivery, captured observation and automatic confirmation preserve actual IDs and complete diagnostics. Unknown ACK recovery reads originals; it never reexecutes Source. |
| `validator_native_original`, controlled installation observation and `ConfirmationIo` | Actual current native read projections share bounded snapshot/physical-connection custody. Interrupted/abandoned exchanges remain owned until acknowledged cleanup; shutdown drains after real service callbacks join. Controlled qualification remains explicitly invoked development work, not installed startup qualification. |

The source inventory used `rg --no-ignore` over every Rust occurrence of
`reborn_component_review_evidence`. Test-only inserts are resource/integrity
fixtures, not new production or approval writers. Applied old migrations,
formats and immutable historical rows are preserved.

## Actual evidence

Earlier unchanged workflow custody/capacity evidence remains in
[the custody receipt](2026-11-30-workflow-record-custody.md) and
[the captured-capacity receipt](2026-11-30-workflow-captured-capacity.md).

The final full-feature five-package all-target Clippy gate passed with warnings
denied (20.272 seconds). The worker and Composition/Engine/Skills test programs
were built with `postgres,skills-db` and their actual dependent features. Build
inputs, artifacts and dependency audits are retained under
`target/validation/b1-component-observation-build-20261201-r26/`; strict output
is under `target/validation/b1-component-observation-strict-20261201-r26/`.
The Composition executable SHA-256 is
`c4d793f827a901c64af1a4a8876c709bd9dd354e70e6154bd43be5547ca01deb`.

Nine real PostgreSQL cases passed on that retained executable in r26: actual
JSONB transfer boundaries/rollback (25.178 s), complete large Source with later
smaller settings (75.867 s), confirmation ACK loss (29.485 s), actual Source
observation rollback/readback (35.009 s), private cancellation terminals
(31.945 s), previous-schema private originals (32.037 s), cold-process delivery
(49.829 s), delivery ACK loss without Source replay (28.914 s), and controlled
qualification/original readback (260.286 s). The large Source case also runs
component SQL exact/one-byte-over/escaping assertions; the rollback case checks
an actual old V219 row through upgrade. The resource-only transfer fixture
claims no native or approval authority.

The remaining shared workflow boundary was run as one existing test on the same
retained executable: `captured_workflow_capacity_retains_large_native_facts_after_settings_change`
passed in 26.551 seconds, one passed, zero failed/ignored. It includes the actual
large inspected workflow, smaller-settings restoration, malformed carriers and
the SQL exact/one-byte-over escaped-envelope assertions. Evidence:
`target/validation/b1-component-observation-accept-20261130-workflow-boundaries-r27/`.
The date prefix of these acceptance directories is historical; executions were
on December 1. The r27 evidence explicitly records that embedded CHANGELOG text
changed after compilation: this case tests r26's original embedded package,
not an unbuilt successor package identity. No recompilation equivalence for that
documentation change is claimed.

Complementary Modal Apple product build job
`077795ea-d227-49af-9924-4a9b9a391f11` passed with verified collected artifacts.
It used its sealed production inputs; the subsequent r26 correction was confined
to a test-module import. Product compilation is not native test execution.

The original-read cancellation, deadline and shutdown gates additionally passed
in r24, including both current native projections and later physical cleanup
acknowledgement; see subplan 16 for those exact scopes. Failed predecessors are
retained and not reclassified as successes. All owned temporary PG fixtures
stopped normally. Every named Screen ended; final notification acceptance and
actual chat receipt were checked separately.

## Continue

Return to B1-04/B1-07's complete required-check-set and phase work in their
existing owners. Passing structural observations remain structural. Do not open
the authored approval writer, graduate a queue item or claim a full workflow
merely because transport/persistence succeeded. B2/B3 consume these existing
boundaries; they must not implement parallel observation/approval services.
