# PR 3: retain exact Source capture and reuse checked original retries

Qualified Source Work now retains its complete `validator-input-capture/1`
document as a JSON object in `validator_structural/2`, with the same original
document checksum. This avoids a second string-escaping layer for large typed
inputs. The outer `private-work-definition/1` and `/2` contracts and all existing
structural/phase formats remain readable; old rows are never rewritten.

V235 extends the existing native preparation guard. PostgreSQL `json` extracts
the exact original lexical document for its byte hash; the already decoded
`jsonb` object supplies structural predicates. Normalized `jsonb` text is never
substituted for the original bytes. Complete domain/input values stay separate
from small internal metadata objects, avoiding repeated copies during metadata
checks. Every Work, root, worker, subject, selection, preparation, workflow and
input predicate remains, alongside independent whole-envelope SHA, original-size,
FK and immutability constraints. Structural `/2` maps only to the existing
structural Work request, never a phase, Prefix or Pure-case request.

Internally tagged Serde buffers cannot retain a nested `RawValue` lexeme. The
reader therefore reconstructs the existing strict capture codec's canonical
encoding. An independent whole-envelope canonical-byte check rejects different
encodings, and historical verification checks every original and typed input.
The encoding case covers old/new carriage, complete byte counting, a one-byte-
short bound, exact capture hashes, invalid JSON, and a reordered capture with a
recalculated checksum. The qualified restoration case additionally compares the
actual PostgreSQL lexical readback with the original capture bytes.

An idempotent Source retry now reuses the full checked subject already read by
the existing review store in the exact same still-open transaction. Its existing
checked-subject selection and validator readers enforce that transaction's
identity. Complete Work, definition, actual worker and historical-input checks
remain mandatory. Other callers keep their full original readers. No new cache,
approval, policy, deadline or cross-transaction proof is introduced.

## Native acceptance

R1089 freshly compiles the final eleven source files, including embedded V235,
in the canonical target with `postgres,skills-db,test-support`, default test
optimization level one, debug assertions and overflow checks. All five exact
actual cases pass, with zero skipped:

- Full L01 UTF-8/300,000-node and paired-reference reductions, including original
  retries and readback after acknowledged lower settings: 42.19 s.
- Source preparation retained across changed settings and exact SQL lexical
  readback: 33.57 s.
- Concurrent original finalizers after producer/wake loss, sealing once: 36.05 s.
- Cancellation of an unsealed original without making it ready: 32.92 s.
- Genuine V207 retained validator original upgraded through current migrations
  and executed through native Q1: 33.07 s.

Strict affected library Clippy and repository formatting pass. Selected source
and actual worker remain unchanged. Every own process group, process and
PostgreSQL PID file settles. No SQL/deadline interception or observer is used in
this compiled batch. Screen completion is accepted, actually received and its
socket ends. The unchanged encoding case previously passed in R1077 and Linux
R1078; R1089 does not repeat it solely for a larger count.

Receipt: `target/validation/pr3-source-json-native-r1089/result.json`.
Executable SHA-256:
`adef75d08261c7804a955901a50f6cd7803f3fb36b4d63b5e99e763787ada6c2`.
Adjacent worker SHA-256:
`8e15a6eec2fa4591cf617ca635ac28a818d70160b34cecaa74d76c3f276f797a`.
Source manifest SHA-256:
`e7133146dd8e00cda427a6047435911852483dbde0fc61b38dc66beef1e4432d`.

## Linux acceptance

Fresh same-source R1090 passes all six actual cases, with zero skipped, on
private qualification head `f2f311ace4fd0c19cadb7a7070f768a19621fc0a`:
[actual job](https://github.com/chtugha/brassclaw/actions/runs/49343044788/job/151843328911).
The unchanged full L01, including the large pair and original retry after
acknowledged lower settings, passes in 29.96 s. Encoding passes in 0.06 s;
restoration, concurrent finalization, cancellation and genuine retained upgrade
pass in 17.80, 18.09, 17.23 and 17.35 s respectively. Fresh strict affected
library Clippy passes. Every own process group, process and PostgreSQL PID file
settles; selected source and actual program/worker remain unchanged. Screen
completion is accepted, actually received and its socket ends.

Receipt: `target/validation/pr3-source-json-checked-linux-r1090/verified-remote-result.json`.
Linux executable SHA-256:
`6e34c85d3f307aaff4947fb969f7eee640fe0e7b63cace45304db72b345c3766`.
Actual adjacent worker SHA-256:
`5709bb11f6a9293a66608d1c515c84af9dae3b184d6879d2f55bccb166559eb1`.
The private qualification workflow is not part of the PR. These two platform
batches qualify the exact eleven source files, not the complete library matrix.

## Diagnostic scope and resource custody

Earlier R1078 passed five Linux cases but the original large pair exceeded the
unchanged two-second Source seal I/O deadline. R1079/R1085 still failed that
seal; R1087 passed all initial seals but failed the later original retry after
settings reduction. R1082 native SQL timing measured 810.657 ms for a
30,074,082-byte individual guard and 1,760.391 ms for a 58,396,302-byte pair,
without a lock wait. Its collector raced teardown and failed before final
resource inventory, so it remains diagnostic only. Small metadata was recovered
by bounded ZIP-member reads with CRC/SHA verification; no complete ZIP digest or
final process inventory is claimed for that run.

R1080/R1086/R1088 native experiments and their Linux counterparts retain 44
full old/new SQL result/error comparisons on genuine Source preparation. These
support predicate preservation but do not replace fresh compiled acceptance.
Prototype failures and bytes remain in their original receipts.

The previous native executable is gzip-archived with restored SHA verification
before replacement. R1081 stops before Cargo because conflicting Darwin lock
mechanisms reject its preflight; it runs no tests and removes no cache. R1089
uses one exclusive flock. Necessary cleanup removes only explicitly reviewed
closed incremental sessions after open-file and lock checks, preserving current
sessions, executables, libraries, worker and evidence. Compiler disk reserve
briefly falls below its floor before closed-cache cleanup restores it; continuous
reserve compliance is not claimed. Detailed cleanup receipts stay in the R1089
output. No process is interrupted or whole target cleaned.

These checks establish only this retained Source/capture/retry package. They do
not establish complete PR CI, installed activation or full v3 completion.
