# PR3 original claim custody — 2026-12-16

Source parent: `18989198b89e2d9ee3060758e53ef20f631435a5`, plus the reviewed three-path claim-custody diff. The three-path staged code patch SHA-256 is `164b87054d2e2ec57507b8bb2df75aa2240a2caca60573ac42ff5406c1fdcf93`. This ordinary receipt is excluded from that code-patch identity.

A multiplexed worker selected between a new storage claim and completion of an active execution. Completion discarded the claim future even when PostgreSQL could already have committed its claim. The claim could therefore exist without its driver/heartbeat ever starting. The worker now retains that exact future while polling existing executions, then consumes its result once. Cancellation before claiming stays effective; an already in-flight storage result is collected and the same claim is drained under existing cancellation/custody rules. There is no replacement claim, reconstructed lease, widened timer or task replay.

The preceding complete [published Tests run](https://github.com/chtugha/brassclaw/actions/runs/49742063480) on `e747d95e28a0eff743ad32b010997b4ee5b6c2b6` records 1,874 names: 1,866 passed, one failed and seven existing ignored. Its sole failed aggregate case contains one `reconciliation_required` original with no terminal/delivery among five settled siblings. Those metadata are consistent with the identified loss window; the hosted log does not independently identify every causal event.

Linux `rustc 1.98.0 (88d9e12ae 2026-08-18)` rebuilt the actual Composition library/test program with all features, test optimization level 1, debug information level 1, debug assertions, overflow checks and native unwind sections. All seven selected cases actually executed and passed, with zero failed or ignored. Strict Composition all-target/all-feature Clippy with `-D warnings` passed. The complete listing contains 1,605 library names; that listing is not a full-suite execution. The focused cases were:

- `runtime::tests::original_pure_case_tests::claim_custody::native_private_claim_survives_sibling_completion_during_commit`
- `runtime::tests::original_pure_case_tests::behavior_aggregate::native_original_behavior_plan_bounds_complete_case_sets_before_copying`
- `runtime::tests::original_pure_case_tests::native_original_pure_case_records_real_return_exception_and_contract_defect_without_approval`
- `runtime::tests::original_pure_case_tests::native_original_pure_case_many_control_yields_keep_fixed_receipts_and_parent_usable`
- `runtime::tests::original_pure_case_tests::native_original_pure_case_cancellation_fences_begun_case_without_poisoning_other_tasks`
- `runtime::tests::original_pure_case_tests::native_original_pure_case_provisional_observation_cannot_settle_before_real_factory_ack`
- `runtime::tests::private_work_admission_tests::delivery_snapshot::actual_delivery_commit_ack_loss_reads_original_in_read_only_snapshot_without_replay`

The unchanged complete aggregate case executed all five scenarios, including scenario 2. Original return/exception/contract-defect, repeated control yields, begun-case cancellation, provisional observation and real delivery COMMIT-ack-loss controls also passed. Existing production deadlines and scenario assertions remain unchanged.

The new regression uses the actual public original-Case API, installed global VM, original worker and a private native PostgreSQL instance. A deferred constraint trigger holds the second real claim at COMMIT using an advisory transaction lock. The first actual producer finishes during that wait. After releasing SQL, both original values must reach normal settlement with one claim generation, one claim attempt, one Tool invocation and actual native delivery per original. The fixture never creates a substitute claim or a successful response.

Native macOS strict `brassclaw_reborn` all-target/all-feature Clippy passed at the same frozen source. Eleven actual package targets compile; no behavioral execution is attributed to that lint run. The native strict log SHA-256 is `0b88bea0ad11388109438b46ab4266c104b2b9e73af786a81a3bdb691c979a2e`. Final Rustfmt checking covers all 13 outgoing Rust paths, preserving their bytes.

Both batches retain exact actual source/features/profile, logs and process results through their existing validation receipts. The independently checked Composition program SHA-256 is `0a0db3b279171f4df7ec1c473753eb31f050fe83fd39477a9fc00bce3f5bf908`; the actual retained R1292 worker is `0b03226e931ca98920e5966789220d36b4e5dc9cb745f82e249e5f7daf52ae29`. Its 1,011 actual build inputs are unchanged; its earlier 105 cases keep their original attribution. Current logs/programs and full 10,348-entry source maps are retained at `/Users/ollama/brassclaw-target/validation/pr3-claim-custody-linux-r1325/accepted.json` and the corresponding native `pr3-claim-custody-native-r1326/accepted.json`. Own PostgreSQL processes and child groups ended before temporary cleanup. Both final notifications actually arrived and both Screen sockets ended; successful starter calls are not used as result evidence.

The new head’s combined CI remains authoritative and pending. This change does not establish natural guided Tool Auth continuation, public tenant-wide uninstall completion, dependency-advisory remediation or complete v3 support.
