# PR3 original queue carrier

## Observed failure

The dedicated Ubuntu 24.04 run
[49226464986](https://github.com/chtugha/brassclaw/actions/runs/49226464986)
compiled the complete 1,559-case Composition library from diagnostic commit
`54ec95b018fefe8c026be21f215684540343247e`, whose runtime source matches PR head
`a8887611307dde4e994867eafb73903a5e27c9c7`. The only differences were the
separate diagnostic workflow and its guarded logging scripts. Test optimization
was level 1; assertions and overflow checks remained enabled.

All five selected original cases executed in independent native processes. Four
passed: L01, authored Catalogue activation, actual delivery COMMIT-ACK loss and
cold-process original delivery readback. The escaped queue case failed its
existing two-second authoring deadline before `author_commit` began. This
isolates that failure from the complete partition's process history. It does
not establish the cause of the four cases that previously failed in full CI.

Every case configured its own guarded test-PostgreSQL timing and ended with no
remaining owned process group, temporary PostgreSQL process or postmaster marker.
The SQL instrumentation retained all original predicates and first verified the
exact original function bodies. These are diagnostic results, not full CI
acceptance. The original source and artifact hashes remained unchanged.

The original queue trigger reached its final comparison shortly before the
deadline, while the INSERT was still active. Its measured stages included
200.972 ms parsing the seal, 121.244 ms retained agreement and 134.451 ms reading
the current row. The original transaction never reached its COMMIT call; this
observation does not authorize replay or reinterpret an unknown write outcome.

The retained artifact ZIP is SHA-256
`698fd8e5a25cbd22ac64209c0dc3e1fb2bd43a2ab2e12082b9cf7e139689ff3d`.
The local archive, full case logs and PostgreSQL measurements are under
`/Users/ollama/brassclaw-target/pr3-r939-diagnostic`. Its actual test program was
`1ad724ad030ea72e9e7fcaff1eb228c77b6875362d595ed81d88c707fa7eac8a`;
its Monty worker was
`fe2b7880724d8294804d639b2d76fa6263155cc34604d1672f472e9c954e5aae`.

## Bounded correction

`validation_review.rs` already decodes the complete captured row as a `Value`
and checks the changed-root agreement through SQL while holding the existing
queue-before-component locks. When that locked queue has no proposed overlay,
the reviewed document is the original captured row itself. The authoring caller
now preserves that checked carrier directly instead of serializing its large
`Value` again. A proposed overlay still uses its separately checked reviewed
document. The marker is private and derived from the actual locked proposal.

The outer binding serializer, checksum, independent INSERT trigger, exact original
reader, original request membership, transaction boundary and deadline remain in
place. The `Value` decoder remains, including its refusal of unrepresentable old
JSONB values. Existing immutable bindings are neither rewritten nor re-encoded.
Same-ID requests continue through the existing original readback path.

## Validation status

Rustfmt and whitespace checks pass. R941 rebuilt the current native library and
passed all 18 existing original-queue cases, including overlays, joint subjects,
historical originals, competing writers, transport loss and the large escaped
carrier: zero failed or ignored, 44.34 seconds of native execution after the
11m59s compilation. The selected unchanged worker and independent model oracle
passed their identity guards, and the complete captured source remained unchanged.
No owned process group, temporary PostgreSQL process or postmaster marker remained.
The Cargo log is SHA-256
`2bb0e6f8a61d5c296e133700e148440cab55d61e48f4412a106c8756257bdce5`;
the detailed receipt is `target/validation/pr3-queue-carrier-local-r941/result.json`.
The final Screen notification was accepted and received, and its session ended.

R948 also passed native library Clippy with `-D warnings` and the same features;
its frozen source remained unchanged. The log is SHA-256
`c53ff53fab27e897946c1dc2dbead49e055e841cc97ed200615a55024af6d5ad`.
Its final notification was accepted and received and the session ended. Before
the required package-scoped disk cleanup, R947 archived all five existing native
Composition test programs and verified complete gzip restoration hashes and
original modes. Those archives are under
`/Users/ollama/brassclaw-target/pr3-native-programs-before-clean-r947`.

R942 was refused locally before any cloud upload or execution because the Linux
Modal activation record is absent. A prepared image and older compile receipts
do not establish activation. Linux execution of the corrected case remains
required; the earlier diagnostic is only its failing baseline. No CI success or
deadline repair is claimed at this point.
