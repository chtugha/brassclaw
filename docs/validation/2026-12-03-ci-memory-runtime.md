# Durable memory regression through the initialized runtime

Accepted supporting correction under subplan 27. The factory regression invoked
memory Tools on substrate-only services. Their embedding source slot is deliberately
unattached until `build_reborn_runtime` installs the actual database-selected source;
its failure must not be interpreted as an unconfigured provider.

The test now builds the full runtime, verifies genuine unconfigured embedding
selection where that source is enabled, and shuts each runtime down before the
next build. The native PostgreSQL accounting path uses a multithread Tokio test
runtime and the existing explicit finite fixture memory settings. Production
attachment, failure behavior, provider selection and Tool implementations are unchanged.

## Observed acceptance

R158 reproduces the original `OperationFailed` with the unchanged R156 executable
and exact archived source, in 4.683s. Its dedicated PostgreSQL resources are clean.
R159 passes all-target strict Clippy for `brassclaw_reborn_composition`, features
`postgres,skills-db,test-support`, `--locked`, `-D warnings` in 33.643s. The next
build is refused before Cargo by the disk-space guard. Neither failed run is
reported as acceptance.

After removing only superseded incremental sessions, R160 verifies identical full
source inputs and reuses that strict result. The actual libtest build passes in
328.832s. `factory::tests::native_hybrid_memory_tools_preserve_documents_and_search_after_rebuild`
passes in 97.013s: one passed, zero failed/ignored. It proves ordinary registered
write/read/search/CAS patch across three full runtime builds, persistent actor/
conversation binding, actual source attachment, acknowledged shutdown and refusal
when the durable filesystem pool is closed. No model or foreign database is used.

Source base: `f5f01d3a5d24a4db3429ce6b5af6dc76398e2859` plus the reviewed test
change. Factory source SHA-256:
`ad60aaacb0201ff23211d447a2dbf6996fa4d70ec17fad17747bd128c16bd27e`.
Full source manifest SHA-256:
`78e544fb6e15b91f0ea836081316ade1b34af2ef4dcaebd9fa0ede13db013824`.
Test executable: `06055537531eed42606c55cbdea8678e322ce781298c1ed0a14f901eed4de13e`.
Actual normal worker: `80a285ddb7b291ef12af850b00a6dcd6981f3312966bf8532312a15e119f0d4d`.
Case log: `750067ae1b92e4a92143328e46282a5ceabd58bf3647dba787cd55275314ea2f`.

The fixed executable/worker and complete immutable source snapshot are verified
before and after execution. No owned postmaster files or processes remain.
R158/R159 failure and R160 success notifications were received; their Screen
sessions ended. Full artifacts are under `target/validation/ci-memory-diagnostic-20261203-r158/`,
`ci-memory-runtime-native-20261203-r159/` and `ci-memory-runtime-native-20261203-r160/`.

This is the actual macOS native memory caller regression, not full CI, universal
native qualification, complete Q1 or completion of any Bob plan. Ledger changes
alone establish no installed uptake.
