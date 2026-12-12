# Transaction-bound standalone Pure own-review reference

Parent: `6c0d5dedb07cf700a139449d2532b8d4a75950d8` on
`codex/b1-catalogue-qualified-phase`. This extends the
[original decision API](2026-12-11-pure-original-human-decisions.md).

The existing strict original-decision reader now returns a
`VerifiedComponentDecision`. Only an approved original contains a
`VerifiedPureOwnApproval`. Its private fields and constructor, absent JSON/Clone
interfaces and borrowed actual transaction prevent a receipt or selection DTO
from manufacturing authority or carrying the checked value beyond its snapshot.
It retains exact root, approval/subject/decision identities and digests, native
phase confirmation/qualification digests, supported authored profile, original
context and canonical public interface/exports. Original context is provenance,
not approval of each dependency or a future compatible selected graph.

Historical GET and exact decision retry use this same verifier and project the
receipt before closing their transaction. No second Q1/human verifier, service,
queue, model call, SQL format or migration is introduced. Parsed public exports
are retained from the existing interface parser rather than parsed a second
time. Original context copying uses a fallible bounded reservation. Serialized
approval/interface bytes and historical `/1`/S guards retain their meaning.

## Evidence

- R710 Composition `postgres,skills-db,test-support` all-target Clippy
  `-D warnings` passes in 34.232224541 seconds; log SHA-256
  `04b01806dcc89f1c854a6d6f166d90b08bfdd9565c45074b0c7df142723305e9`.
- R711 macOS build/collection are verified: job
  `3d56f6e8-7697-49e1-91de-95c8c3cbe809`, App `ap-zf9v0p7UbSePjveBNRyRyT`,
  image `im-qm70mVr4NTtFZgxk748qWZ`, source manifest
  `1282b9fa39ad21a19031375ac9d8e38efc7fb4963ebb68349d46ed5f84180f6b`.
  Remote duration is 1132.098299367 seconds. The rebuilt 433,958,816-byte libtest
  SHA-256 is `5b33381c9d309624f5993a85a4070401e70d24738b5639ea6c968e33a35d849b`.
  Worker SHA-256 is `c827cbbe7470c429e7a6ac04aee56e7dca9d68cf83198a2cbd825fef64cf68d7`;
  pgvector archive SHA-256 is
  `6ddd1e53b324ac961d63e930329e959ee99ea89ad1018f68f6b2fb43b4ad0280`.
- R713 has three actual unit passes for canonical interface and original-view
  bounds/gate binding. R712's complete genuine Source/plan/Case/Factory/Q1/human
  decision fixture passes: one selected test, zero failed/ignored,
  91.519961792 seconds; log SHA-256
  `ce40a42b64ed9eaff097c807104ccd242b922bdf8f64346910e66ca458301a0a`.
  It reads the actual opaque reference before/after restart, verifies identity,
  export/interface and native provenance digests against retained originals,
  and confirms a rejection carries none. Existing real COMMIT-ACK cuts, rollback,
  distinct reviewer, stale allocated head and no Case/Q1 replay also pass.

Sources and all three artifacts are checked before/after execution; independent
accepted records, actual commands, logs and process-end checks are retained under
`target/validation/b1-pure-own-reference-{strict-20261211-r710,unit-20261211-r713,native-20261211-r712}`.
The four reviewed source hashes are in
`target/validation/b1-pure-own-reference-reviewed-source-20261212.json`.
Own PostgreSQL/postmaster/worker/process checks are empty. R714 retired only four
audited superseded query/graph cache files under locks and no compiler/open-file
checks; current sessions and executables/receipts were preserved. Exact audit:
`target/validation/b1-pure-own-reference-cache-r714.json`.

Build outcome and delivery are distinct: R711 compiled successfully, but its final
notification was **not delivered** (`accepted:false`, Daemon RPC deadline expired).
The local result, verified collection and ended socket establish build completion;
no message was replayed. R710 and R712 final notifications were accepted and
actually received. All owned Screen sockets have ended.

## Remaining work

This is the bounded original-fact capability, consumed by the existing GET/retry
path. B2 still needs resolution from its exact approval-ID selection, checked
compatibility/carriage and coherent publication/task consumption. The native
fixture uses a standalone root with empty external context; it does not certify
nonempty successor graphs, installed Pure upgrades, other classes/joint approval,
B3 presentation or full hosted/Bob gates. No catalogue activation, Tool permission,
native Linux/CI result or installed uptake follows from this packet. Controlled
test notes do not claim a real human performed semantic review.
