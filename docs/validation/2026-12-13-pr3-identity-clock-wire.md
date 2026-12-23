# PR3 identity clocks and PostgreSQL timestamp binding

Identity stores now share a private, fallible UTC formatter backed by
`time 0.3.55` with `large-dates`. Their six clock reads retain the former
whole-second `...Z` string representation, including negative epochs,
four-digit ordinary years and signed extended years in -262143..=262142.
Out-of-range clocks return the existing backend error before the affected
write. Stored timestamps are not reparsed or rewritten by this formatter.
The Identity crate no longer directly depends on Chrono; the public Host API
Timestamp alias and other transitive Chrono users remain unchanged. This is
not completion of the separate dependency advisory gate.

Actual PostgreSQL qualification exposed a pre-existing driver mismatch:
V020 declares all three identity tables' `created_at` columns TIMESTAMPTZ,
while the store bound a Rust string directly as that binary parameter type.
The first genuine resolver insertion failed with `error serializing parameter 3`.
All six timestamp INSERT parameters now explicitly bind TEXT and cast to
TIMESTAMPTZ on the server. No schema, migration or historical row changes.
PostgreSQL retains an instant, not the original timestamp spelling; filesystem
records retain the existing string format.

Native R1155 ran the complete actual Identity library in the normal test
profile: **28 passed, 0 failed, 0 ignored**, followed by strict all-target
Identity Clippy and formatting. The previous executable was retained in a
hash-verified archive before replacement. Source inputs and protected older
Composition/worker programs remained unchanged.

- Native result: `/Users/ollama/brassclaw-target/pr3-identity-clock-native-r1155/result.json`
- Native program SHA-256: `b29e62fb529d540b8a4e70b4be142e2eddbaaca267ba05d318df6879ec09f1bc`
- Native test log SHA-256: `f995ccc2d2c815d4d7d8542b45edaefe3a69452bdea19d3b8aad299793dbb1ec`

[Linux R1156](https://github.com/chtugha/brassclaw/actions/runs/49405795396)
qualified private candidate `d97ffc0c5960aeed05b962d2ae8447b2c6f786ad`:
the complete Identity library **28 passed**, and the actual PostgreSQL resolver
case **1 passed, 0 failed, 0 ignored**. It exercises first and returning OAuth
resolution, non-minting channel binding, migrated identity adoption,
verified-email linkage and tenant separation. Ten actual timestamp values
are checked for TIMESTAMPTZ type, whole-second UTC instants and clock bounds;
returning identity resolution preserves an explicitly retained historical instant.
Only fixture-owned rows in its dedicated temporary PostgreSQL instance are
changed. Its process group, remaining processes and postmaster files were absent
after the test. Strict Composition library/test Clippy, strict all-target
Identity Clippy, architecture tests and final source checks passed.

- Linux result: `target/validation/pr3-identity-clock-linux-r1156/verified-remote-result.json`
- Composition test program SHA-256: `0acdb5d587df07c5c454a4f8aa2c76d87a7085e98b97197b31590b984813d681`
- Worker SHA-256: `8d0f190e46494fa8854619a182e4c67ef8e5bcaf401cee29e6de3f8dcd763d68`
- PostgreSQL case log SHA-256: `7dfb8132a93d3b4c76a729f6ed15cc6363f9c1859898506a1a1f50f0c983b6e3`

R1141's fixture compile error and R1145's real timestamp-binding failure remain
failed evidence. R1155/R1156 qualify the corrected source; they do not reclassify
those attempts. Final Screens exited zero, their accepted notifications were
actually received and the recorded sessions ended.

The Linux candidate isolates Identity from the independently qualified Windows
clipboard lock change; the common lockfile combines both reviewed deltas.
Private qualification workflows/helpers are excluded from the PR. No test was
removed or ignored, and no deadline, quota or advisory policy was relaxed.
Full PR integration CI remains a separate required gate.
