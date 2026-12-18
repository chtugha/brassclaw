# Installation writers respect retained removal custody

Conventional PostgreSQL installation upsert, activation and soft-delete now retain
one transaction through their row mutation and a separate subsequent removal
lookup. A retained removal original refuses the mutation, including after its
row-lock wait, and rolls back provisional installation/manifest changes. Only
the existing removal owner may finish its claimed generation. A removed original
also prevents resurrection of that same generation; a genuinely new installation
incarnation remains distinct.

Native macOS R1360 and Linux R1361 each executed all seven real PostgreSQL cases
in `pg_generation_guard_contract`, with seven passed, zero failed and zero
ignored. The two added cases use the actual store callers: conventional
activation/restore/delete refusal, and activation waiting on the real remover's
row lock. Existing tenant, exact identity, retained generation, stale snapshot,
initial manifest and selected-generation lock cases remain in that inventory.
The empty declarative fixture has no Auth originals/accounts, runtime, files or
external effects. Its removal progression does not qualify public cleanup.

Both initial Screens returned 1 only when strict Clippy subsequently rejected
one explicit dereference. The sole correction removes `*` from the transaction
argument; inverse source text/hash checks match the exact inputs used by the
passing behavior tests on both hosts. Those cases are reused. Native R1368 and
Linux R1369 then passed strict Extensions Clippy with all targets/features and
`-D warnings` (seven actual crate artifacts each). Both successful final Screen
notifications were received and the sessions ended. Original failed Screen
results remain unchanged. Dedicated PostgreSQL fixtures and owned processes had
ended before their temporary resources were removed.

Accepted source SHA-256 values:

- `src/pg_store.rs`: `d47711a343953f20e32d08182fa3d65bc0f1adc0a697e62f5374febd9d3ea642`
- `tests/pg_generation_guard_contract.rs`: `0625c8c67bb47c6ccc5af5d3c3d4a9a9a2582028307d3b0f301d70e49d2230ba`

Actual behavior-program SHA-256 values:

- Native: `a5b4a6dc49e88ecbecbd41f00cab0381a87d010488b356d6581086b01f3c5afe`
- Linux: `1761ed332e22949a9d45073be61e34f1becb5982263c4bf765201436f2a27868`

Full source maps, retained exact programs, profile/unwind data, raw logs,
process-end checks and independent acceptance remain under
`/Users/ollama/brassclaw-target/validation/pr3-installation-writer-review-r1359`,
`pr3-installation-writers-native-r1360`, `pr3-installation-writers-linux-r1361`,
`pr3-installation-writers-lint-native-r1368` and
`pr3-installation-writers-lint-linux-r1369`. The latter retains the once-exported
closed Linux evidence for both epochs. Both builds retain assertions, overflow
checks, unwind support, test optimization level 1 and debug information level 1.

This is a persistence prerequisite. It does not connect tenant-wide public
uninstall, fence generic Auth writers, settle pending private Auth originals,
prevent startup rematerialization, introduce a generation-bound public removal
intent, or prove cross-runtime activation publication. Those connected owners
and acceptance cases remain necessary before claiming public cleanup support.
