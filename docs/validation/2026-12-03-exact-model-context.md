# Exact-model configured context and provider prerequisites

Scoped B1 subplans46/32 acceptance in the existing provider/settings, Prefix,
ordinary task capture and final-request owners. No new provider catalogue,
qualification service, runtime fallback or workflow Tool is introduced.

`ProviderDefinition.model_context_windows[model]` retains explicit positive u32
configuration for the exact model. It is separate from prefix/prompt ceilings,
measured full-request input, and output reservation. Exact entries take
precedence; the legacy context field still applies only to the provider default.
Unknown other-model context stays unknown. These are configuration facts, never
measured physical capacity or expert-model quality. Omitted maps retain history;
empty maps clear explicit entries; null/invalid/duplicate entries are refused.
Empty maps are absent from ProviderDefinition serialization, preserving old
canonical definition identities. Typed API/views, mutation proof, publication
CAS, shared Inference/Prefix editor, target enumeration, startup/task capture and
live final guards consume the same existing provider revision.

Prefix specification /1 keeps its historical default-only meaning. /2 records
the exact resolver against its retained provider revision. Neither old bytes nor
running task pins are rewritten. New qualification requires the original's own
context/ceilings as well as current live constraints; a later setting cannot
fill missing original evidence. No model context is derived from input ceilings
or borrowed from another model. The actual existing hashed SQL store accepts
both framing versions without changing its schema or weakening its constraints.

Controlled provider fixtures now supply explicit ceilings for each actual target
and qualify through the real native artifact/design/semantic review/checked
publisher. The live-model test keeps its deliberately different provider default
and actual selected model, restored provider and later external model change.
The embedding test retains its original missing/invalid-space refusal. No larger
endpoint wait, fabricated approval or default substitution is used.

Subplan32's model-free original selector uses one bounded RepeatableRead read-only
transaction and the existing uncertain-connection custodian, recycling only after
COMMIT ACK. It encodes captured input after releasing the connection. The real
bootstrap case is reaccepted below. Both shared Source-submission wrappers pin
submit_inner without raising recursion limits; their implementation hashes are
unchanged from R368/R369's three scoped Source recovery/large-input passes.

R371 all-target Clippy for llm, product_workflow, webui_v2, webui_v2_static
and Composition, postgres,skills-db,test-support, --locked, -D warnings passes
in 182.829s; log `0972d13a970efe764804d52db0567877ea5b494512c8cd7140c9eab5597fc246`.

The twelve affected JavaScript tests pass (observed tool output, no separate
file log retained). R377 first case executes the exact model context decoder/
resolver regression, one pass. R378 executes six historical ProviderDefinition
cases using that same already-built authenticated LLM libtest, all pass.
Unit log `6f3d0e51d2c27355415afae76c2fbb6012c6bddab8c40ebb65feffecbc18bfa1`; legacy log `903ccdaad1e55cba83bd8be469b20b23231a382919d19494b0553510c3d9d4d1`;
unit binary `d574f629c858cf8ef69c0f74555e6c33cb41ce2908c57f34e9546b73f5ffaab4`.

R373 job `f9a94e5d-5eab-410a-aa75-997c8f8bf5b1` completes and verifies collection in
1016.549s. Source manifest `bd90f3e12a4916103878d161cf87089c72b0537a1a101b0c4e9585503a626c29`.
Toolchain receipt: `{"base": "rust@sha256:811d6caab4a84e6148c8722128993c1caf152156868b2b66f3a26af189b0dad8", "debian_snapshot": "20260701T000000Z", "deployment_target": "14.0", "llvm": "19", "osxcross_commit": "27d21e4977c9751d01199c7a226a6faf494c3dd9", "osxcross_sha256": "c94952432565db84f1b3a9e4ba3d44344b1464fcbeb8c7580ab9db1e7c22834a", "rust": "1.98.1", "sdk_sha256": "0c93ec9a911f0ee9b3de343e3b980d3a449370c737f722ca780f1dd0b4f09926", "sdk_version": "26.5", "target": "aarch64-apple-darwin"}`.
Artifact `deps/brassclaw_reborn_composition-c5c58fc79f6f245d`: `e7bc0366bcd7de40a2b5d29ed1403595476651951acbcc2e8fc800702fa0b302`.
Artifact `monty_worker`: `1d17b1e4eaf416b3e1a3c8aa115caab99d77129cb09a96ea6967ce4e7aea762e`.
Artifact `pgvector.tar.gz`: `6ddd1e53b324ac961d63e930329e959ee99ea89ad1018f68f6b2fb43b4ad0280`.

| Actual native case | Seconds | Log SHA-256 |
| --- | ---: | --- |
| `native_global_monty_live_model_selection_retains_inflight_exchange` | 44.102 | `99f964603f33c8f2ea8d5ac1134e51f321589144c7307839c8e6718c1a454040` |
| `native_global_no_match_memory_retains_task_embedding_before_first_use` | 33.077 | `def9dc7293beb5154dced82e58b9f829b52e7d91fcfe58fbebf7c617351714bc` |
| `model_input_limits_use_one_provider_revision_and_preserve_unrelated_configuration` | 7.431 | `20e9674231eb06978a8d9e51ffb89e3009aef1dbbe8a67bdb26787a5a2cffff3` |
| `model_snapshot_reads_original_policy_after_provider_cas_and_lost_response` | 3.197 | `cd8a473e5ccd16e39d12b80893a50500d9b6c0823320f05135b9b832e21567d6` |
| `self_consistent_snapshot_hash_cannot_substitute_provider_facts` | 1.979 | `e17361db62a6e6b76822e732c64e52788b5c2ee754ae115b119cb72d72c88cf2` |
| `historical_missing_limits_and_nondefault_context_remain_unknown` | 1.985 | `c8af73bc42d8e2ad670f95b177e3bb401896d6038d6e76ed1de899235f420345` |
| `exact_model_context_successor_preserves_default_only_originals` | 4.135 | `2b8ed47402960a128c9fc6806d0c2fc1da6373237ab32a48162ada8f0731f76d` |
| `native_scoped_acceptance_retains_sources_and_guards_both_task_roles` | 4.428 | `dbe76534913b869a3eac6f0847d58fe80a5c8d837b1e58096aac19381bd9071c` |
| `native_nondefault_model_context_retains_originals_and_guards_both_task_roles` | 4.480 | `08a5e570eb98af57f5305c3b9ff462b0eb0fbfe1193a0259a5b7e59e5423aa03` |
| `native_use_bootstrap_is_atomic_original_model_free_and_preserves_manual_setup` | 33.680 | `635cbdee639a96f6f15ff552e2aebc3da5e1a642ea718c23ef2aad03c6e558bc` |

Each native selector executes one real case, zero ignored; full source and
artifact hashes are verified before/after. Two independent groups use their own
temporary PostgreSQL/controlled HTTP peers and actual retained normal workers.
Owned peers stop orderly, no owned postmaster/process remains, notifications
are received and associated Screen sessions end. No external model-quality,
full class Q1, authored approval, full CI, Main or Bob-plan completion is claimed.

Preserved failures: R361's two Prefix prepare conflicts led to this connected
correction. R372 refuses before Cargo on the disk gate. R377's first real unit
passes, then its second Cargo preflight is refused by the disk gate; it is not
reported as a successful whole invocation. R378 directly executes the already
built current binary, with hashes verified before/after, rather than recompiling.
R376/R379 retire only superseded/stale incremental graphs of affected packages
under the permanent Cargo lock; current graphs, binaries, rlibs, source, receipts
and permanent locks remain. Earlier R359/R366 layout failures and R360's stopped
cloud job retain their original scope; no unknown compiler result becomes pass.

Continue subplan27's Pure policy/readiness, MCP corruption, catalogue/publication
and transcript clusters, then B1 profile/phase/behavior/Q2 and B2/B3. R342's
independent concurrent startup deadline and the temporal dependency migration's
actual B2-06/B2-07 worker-retention prerequisite remain open. No green full-CI or
release gate follows solely from this scope.
