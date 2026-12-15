# PR3 compact original queue carrier

The complete published b9 Composition run still exceeds the existing two-second
authoring transaction budget while storing a large escaped original queue
binding. Commit has not started. The previous Source parsing/serialization
improvements do not fix that observed storage result.

New originals use `component-review-queue-binding/2`. Its explicit
`reviewed_bytes: null` refers to the exact `component_bytes` string when the two
carriers are identical. A changed overlay retains its separate complete string.
The expanded internal contract, complete original, subject/root/base references,
queue projection, scope checks and checksum validation remain. An absent field
is invalid. The Rust reader rejects unknown/duplicate fields, wrong types and
noncanonical encodings. Runtime data is not turned into executable source.

The reader still accepts exact historical `/1` seals. An identical retry adopts
the retained seal's existing format for its byte/checksum comparison and returns
that same original; it does not rewrite it as `/2`. V236 replaces only the
existing INSERT verifier's format/reference interpretation. Its other complete
projection/refusal checks remain. No applied migration, old row, checksum,
approval, resource quota or deadline is changed. New `/2` writes require this
migration and the updated reader; there is no silent older-format fallback.
This does not certify old binaries reading newly authored `/2` records.

The former large-seal regression remains a genuine historical `/1` acceptance:
the fixture inserts its exact old serializer bytes through the real native
guard/checksum constraints, then uses the actual HTTP retry/readback path.
Its expanded seal still exceeds 64 MiB. A separate new case submits the same
near-revision-limit escaped source through the actual current HTTP writer and
verifies `/2`, single-copy storage, exact capture and identical retry. Neither
case truncates the original or increases the authoring budget.

The upgrade case retains a genuine V231 original before ordinary migration,
then checks that its bytes/checksum and original retry survive. Its native
differential probe preserves the existing 36 `/1` mutation comparisons and adds
36 equivalent `/2` comparisons. Both sets report no acceptance/refusal
differences. Explicit `/2` null is the supported reference; the corresponding
missing field is tested as a refusal rather than pretending null is invalid.

Native R1148 successfully compiles the actual Skills library with `db-store`,
but its supervisor initially selects the wrong namespace and runs no tests.
R1150 uses the exact resulting program and runs the two intended codec tests:
**two pass, zero fail and zero are ignored**. Its result collector then looks
for an old filename and fails. R1152 verifies the original command exits,
actual log summary/hash, unchanged source and actual Cargo artifact without
recompiling or repeating those passing tests. Strict Skills all-target Clippy
with `db-store` and workspace formatting pass. The failed supervisors remain
red; the actual compile and test evidence is retained separately.

[Linux R1149](https://github.com/chtugha/brassclaw/actions/runs/49401721749)
builds the actual Skills, worker and default-feature Composition programs.
Its complete discovered `pg_review_submission::queue_tests::` inventory runs:
**20 pass, zero fail and zero are ignored**, in 62.421 seconds of case execution.
The two actual Linux codec tests also pass. Cases cover large new and historical
originals, operator/Q2 readback, competing writers, lost or held commit ACKs,
scope/CAS refusals, malformed guards, complete document capture and upgrade.
All own process groups, PostgreSQL processes and postmaster files are absent
after every case. Strict Composition library/test, Skills `db-store` all-target
and PostgreSQL integration all-target Clippy, architecture and final source
verification pass. No component Q1 or human Q2 is inferred from store fixtures.

- Exact private Linux head: `eeb56d4a77c2b13e108d5076bea49e5493e89aab`.
- Native codec program SHA-256: `9de4772619ed667aa1dcd3a4754836c1eb302fc6ca3b086b356d52d23eb80e77`.
- Linux codec program SHA-256: `077862a35b67ebb55a6a67e3be552857beba3ef439b5db404ba7a9db8763f669`.
- Linux Composition SHA-256: `91db90b1198cdf7266bab1b1a8f8913edbae2ccb2f60720bb44a948be0bd4744`.
- Linux worker SHA-256: `6eacac1e4de9327da91e2d51f283c2ebb99d0e9087cfe320aa5edcc211103e7b`.
- Native acceptance: `/Users/ollama/brassclaw-target/pr3-compact-queue-native-r1152/`.
- Exact Linux sources, cases and log hashes: `target/validation/pr3-compact-queue-linux-r1149/verified-remote-result.json`.

The native protected Composition/worker programs and current inputs remain
unchanged. Linux retains its actual programs and diagnostics in artifact
16814739502. The final monitor exits zero, its notification is accepted and
actually received, and its recorded Screen session ends. Private qualification
workflow/helper changes stay out of the PR. This bounded package still needs
the later combined exact-head PR matrix; it does not retroactively change b9's
failure or establish all runtime/approval/cutover gates.

## Same-transaction original subject reuse

An identical queue retry already restores its complete immutable review subject
under the authoring transaction. The queue reader now accepts that existing
owner's `CheckedReviewSubmission` from the exact same still-open transaction,
instead of restoring its graph again. The caller cannot construct or mutate
that token. Queue identity, subject identity/checksum, exact canonical bytes,
whole-byte SHA, request membership and actual SQL projection checks remain.
Readers without the token retain their complete historical restoration path.
Neither the two-second authoring budget nor any size/transport limit changes.

[Private qualification run 49447294440](https://github.com/chtugha/brassclaw/actions/runs/49447294440),
head `80a926e3b4d46579efaedfae748e585fa32d7dd3`, passes eight actual PostgreSQL
callers with the public CI feature shape and ordinary optimized test profile:
the failed near-limit escaped historical `/1` original, large compact `/2`,
wrong-subject/CAS, operator retry/Q2 historical readback, lost COMMIT ACK, joint
subject, foreign payload and upgrade/native-refusal cases. The wrong-subject
case additionally accepts the correct checked original and rejects both another
original and another actual transaction. Every selected case reports one pass,
zero failures/ignores, and no remaining owned process group, server or postmaster.
The large historical case takes 15.44 seconds including fixture setup/cleanup;
this is not the authoring-transaction duration or a cross-runner performance bound.

Strict Composition library/test Clippy, strict all-target/all-feature Skills
Clippy, both existing queue wire-encoding tests and the actual dependency-boundary
case pass. The three source files and actual test program remain unchanged
through the case run. Native exact-source formatting also passes. The program
SHA-256 is `d486f034721a71fa8edc8100fe23fe558c46cb47f0b9498be88c332c88db7e6f`.
Artifact `16838431469` retains the actual programs, source identities and case
logs (archive SHA-256 `d38b51e45cb3240a3cad24cec7d679c63149486107c7868488afc7e3e5dfe24e`). A worker artifact is retained but these
store/operator cases establish no Monty execution or new Q1/approval result.

The local watcher exits one after its GitHub connection resets during later
Clippy checks. That Screen failure is retained, its final message is received
and its session ends. Independent exact-head readback confirms the same original
remote run completes successfully; no build or test is rerun. Scoped records
are in `target/validation/pr3-checked-queue-linux-r1192/verified-remote-result.json`.
The complete published `fe1b483a72` matrix remains red as recorded separately;
this candidate's targeted pass does not retroactively qualify that matrix or
prove the separate Source-seal deadline has been repaired.

## Current projection of a two-root function original

The existing current-queue reader restored the same immutable subject graph
separately for every bound queue row. It now obtains one fully checked subject
in the same PostgreSQL transaction and passes that checked value to each existing
binding reader. Every per-row identity, checksum, root/base membership, exact
queue bytes and live component projection check remains. Empty Q1 queues and
the single-row Q2 restriction retain their existing behavior. No approval or
freshness grant is inferred from this reuse.

[Run 49454174035](https://github.com/chtugha/brassclaw/actions/runs/49454174035)
qualified private `fd4789f92245caa4ec6a0cb8c04cf9d9f490856c`: **eight actual
PostgreSQL/worker cases passed**, zero failed or ignored, with strict Composition
library/test Clippy. They cover L01, Source originals/cancellation/substitution,
queue identity, unchanged partner context and operator retry/history. These
cases alone do not cover two changed-root queue rows.

[Run 49459933479](https://github.com/chtugha/brassclaw/actions/runs/49459933479)
qualified private `20d9037b45cc9215032d3b05d39e70b27e8ccab0` with the identical
reader and one new **actual PostgreSQL two-changed-root regression**. Both queue
bindings commit through native guards. The fresh current projection succeeds
only when both captured component rows agree; changing either root makes it
false. Restoring only the test's own unapproved code row makes it true again.
The retained binding bytes and pending states stay unchanged, and the pair is
never treated as a single-row Q2 subject. This case and strict affected
Composition library/test Clippy passed. It runs no worker or Q1/Q2 action.

The latter actual test program SHA-256 is
`892be8a9155e181f325973d7c03954a675346ec7ad5cef758b7ab05176a635bf`.
Both batches use ordinary opt1/debug1 profiles with assertions and overflow
checks, and the public feature configuration. Sources/programs stayed unchanged;
all own process groups and PostgreSQL instances settled. Both Screen completions
were accepted, received and their sessions ended. Detailed results remain in
`target/validation/pr3-current-queue-linux-r1195/` and
`target/validation/pr3-current-queue-two-roots-linux-r1199/`.
Only the reader, regression and this receipt enter the PR. The large L01 Source
pair has no queue rows: this reuse does not establish a Source-seal deadline fix.


## Reduce the retained reader's comparison transfer

The complete published `b2a628022` matrix executes 1,853 unique Composition
names exactly once: 1,845 pass, one fails and seven existing cases are ignored.
The failure is the large historical `/1` original's authoring deadline, after
`checked_queue_read_started` and before commit. The previous two runtime
completion failures pass in this matrix; that does not establish a causal repair.
The original 76 checks finish with 63 successes, eight failures, four skips and
one cancelled macOS Control job that never acquired a hosted runner.

The retained queue reader still decodes and retains the complete original,
compares canonical bytes, checks the whole-byte hash, subject and membership,
and invokes the unchanged native `review_queue_agrees` predicate. For that
comparison only, it now sends actual-object keys present in the retained
revision document. The SQL predicate compares required class fields and every
shared key; actual-only derived caches cannot affect it. Arbitrary shared
metadata remains, missing/null remain distinct, and the original full JSON
decoder still rejects malformed or out-of-range values before reduction.
No stored bytes, migration, guard, approval, size limit or deadline changes.

[Private run 49515863172](https://github.com/chtugha/brassclaw/actions/runs/49515863172),
head `7e600694a1728d28c2ed0fecef030ed2ca09aafb`, passes ten actual PostgreSQL
callers: large historical/current originals, all-eight-class native predicate
parity, field inventory, wrong subject/transaction/CAS, upgrade/72 native guard
comparisons, original operator/Q2 readback, both changed roots, lost commit ACK
and Tool/Skill/binding metadata refusals. Each selected case passes with no
failures/ignores and all its own processes/PostgreSQL resources settled. Three
Skills codec/refusal tests and strict affected Skills/Composition Clippy pass.
The actual Composition test program uses ordinary opt1/debug1 with assertions
and overflow checks; its SHA-256 is
`8c7489aebf9ea71e42e358731f45e885cafea85de58dff899e55637883af9eed`.
Actual sources and programs remain unchanged throughout the run. The job log
contains 229,575 bytes, SHA-256
`1f08e693dbe538db243dbb3e024c22ce93526b8bdf341381619348b1a2e3ce09`.
Detailed evidence is in `target/validation/pr3-queue-agreement-linux-r1224/verified-remote-result.json`.
This targeted pass is not a combined-head CI pass or a measured all-load
stability guarantee. Local formatting and whitespace pass; native compilation
was not started because its actual free space was below the required reserve.
The original local observers ended during a daemon restart; their incomplete
notifications are not reported as delivered. Remote results were independently
collected from the same original jobs without rerunning tests.

## Native macOS queue callers

After Screen supervision and local capacity were restored, R1230 passes the
three Skills codec/refusal tests and strict affected Skills Clippy. R1236 then
passes three actual native PostgreSQL callers: the large historical `/1`
original, the compact current original and all-eight-class native agreement
parity. Each executes once, with zero failures or ignores; own process groups,
PostgreSQL processes and postmaster files are confirmed absent afterwards.

The compiled source is `0d91f5527610f4ac0e534e872b5d6a052d565f54`; its two queue
implementation/test files are identical to published `c4e22c302` and the qualified
R1224 candidate. The separate Audit clock-argument change is included in this
native build. The program uses default/PostgreSQL/root-provider/skills-db/test-support
features and ordinary opt1/debug1 with assertions and overflow checks. SHA-256:
`979854cbf2499e15c67264f58b5281c93fa1cee93fccb4bf0d97012ac91df021`.

R1233 successfully compiles that program, then stops at the capacity guard
before executing any test or starting PostgreSQL. After preserving executable
evidence and reviewing package-only Engine/Workflow cache cleanup, R1236 reuses
the exact program without recompilation. Sources and program hashes remain
unchanged. Both final notifications are received and both sessions end. Actual
artifacts, source manifest and cleanup records remain in the canonical target's
`validation/pr3-queue-native-pg-r1233/`; actual execution results are in
`validation/pr3-queue-native-pg-r1236/result.json`. These three callers do not
replace full macOS Control/native Monty CI execution or establish all-load stability.
