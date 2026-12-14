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
