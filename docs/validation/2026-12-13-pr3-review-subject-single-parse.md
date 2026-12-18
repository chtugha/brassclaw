# PR #3: parse immutable review subjects once per field check

The completed [398 Composition job](https://github.com/chtugha/brassclaw/actions/runs/49156522734/job/151215695395)
observed nine failing cases before its six-hour cancellation. Three reported an
authoring transaction I/O deadline with large immutable subjects. The existing
nine subject CHECK constraints repeatedly converted the same TEXT to JSONB;
the preparation constraint also repeatedly decoded the same policy.

Migration V231 evaluates those existing field, allocation and preparation
predicates together after one subject parse and one preparation-policy decode.
It requires the expected nine-constraint predecessor inventory. Existing scalar,
checksum, lineage and foreign-key constraints, triggers, original rows and
migration history remain intact. Historical migrations are unchanged. Deadlines,
resource limits, approvals and acknowledgement semantics are unchanged.

R896 passed affected-package Clippy with warnings denied, using
`postgres,skills-db,test-support`, library and tests (43.46 seconds).
R895 built the fresh Apple library test and actual Monty worker remotely; its
verified collection manifest is
`a77f2e406abe93412644d6da96674cae9a5815c1d8c2a3e6513fb91d2e37f1b4`,
job `7ebc2c8b-038a-4cf0-90b1-70ba4af2597b`.

R899 executed that program locally against dedicated temporary PostgreSQL:

| Actual selection | Passed | Seconds |
| --- | ---: | ---: |
| New tracked V230 upgrade and predecessor parity regression | 1 | 3.13 |
| All other `pg_review_submission::` consumers | 42 | 88.77 |
| K01 large acknowledged HTTP graphs | 1 | 35.34 |
| L01 acknowledged revision profiles | 1 | 40.60 |

The new regression compares 68 valid, missing and malformed `/1`–`/4` subject
cases against the actual predecessor expressions; applies the tracked migration
runner twice; checks original bytes, checksums, rows, history, retained guards
and triggers; and rejects an actual forged-actor INSERT at the replacement
constraint. Existing lineage and joint-function consumers also pass.

Program SHA-256:
`4ac74a7e3ae9f3c19afb9df12289f560d382cb318bae6741a1aaca79636115c3`.
Worker SHA-256:
`550ec5fb6d50b1638a4687d06e08562e32df8c1b18ceedbafccae414e8c9c14e`.
Compiled sources match the frozen capture before and after execution. The only
later noncompiled input difference is the separately validated gateway-smoke
Python completion wait; it is outside this library artifact.

Detailed commands, log hashes and cleanup checks remain in
`target/validation/pr3-review-parse-native-r899/result.json`. All four groups
returned zero with no remaining owned process, postmaster or worker. The R895,
R896 and R899 Screens ended; their final notifications were accepted and
received. These results establish the stated native scope, not full Linux suite
success or a diagnosis of the other six historical failures. The four complete
hosted Composition partitions on 68b remain under observation before publishing
the next accepted batch.

R901 additionally passed five distinct historical failure selections against the
same verified R895 program, worker and unchanged original budgets: authored
Catalogue activation (46.84s), lost private-delivery commit acknowledgement
(41.87s), original read-only delivery snapshot (42.33s), same-ID capture / worker
fallback (87.33s), and large real Source diagnostics (83.74s). Each fixture ended
without an owned process, postmaster or worker. The Screen ended with zero exit,
no signal/error and an accepted, received notification. Exact case names and log
hashes are retained in `target/validation/pr3-review-parse-native-r901/result.json`.
This raises the distinct R895 native selection to 50 passing cases; it remains
separate from complete hosted-suite acceptance.
