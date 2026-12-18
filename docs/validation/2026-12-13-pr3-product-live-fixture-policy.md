# PR3 explicit Local-Dev fixture policy

On published head `a88876113`, Composition partition 3 passed all 389 selected
library cases, with one existing ignored case. It then reached the Product-Live
adapter target and reported one pass and four failures. Each failure occurred
while building its Local-Dev services, with the actual retained-capability error
`retained capability requires explicit runtime and trust policies`:

- `adapter_bundle_builds_visible_requests_from_each_run_context`
- `adapter_bundle_satisfies_product_live_runtime_readiness_gate`
- `local_dev_adapter_invokes_extension_scoped_grants_with_loop_driver_principal`
- `model_route_settings_wire_default_and_mission_slots`

The [hosted job](https://github.com/chtugha/brassclaw/actions/runs/49225059718/job/151435646433)
and complete log `target/validation/pr3-ci-a888-composition-partition-3.log` retain
the original results. Later integration targets were not reached by that job.

Partition 2 later reached the same target and retained two passes and three
additional failures with that same construction error: per-run authority
resolution, builtin Shell dispatch and model selection-mode override. Its log
is `target/validation/pr3-ci-a888-composition-partition-2.log`;
the [hosted job](https://github.com/chtugha/brassclaw/actions/runs/49225059718/job/151435646411)
also stops before later targets. All three are included in R957's complete
22-case native target below.

All 13 positive Local-Dev constructors in `product_live_adapters.rs` now reuse
the existing public `local_runtime_build_input` owner. It resolves the standard
Local-Dev profile and supplies its policy before service construction. A further
positive Auth-Facade fixture had the same omission and now uses the same owner.
No production constructor, runtime default, trust/grant resolver, capability
assertion or dispatch policy changed. The deliberate missing-policy runtime
negative and the explicit tenant-sandbox policy fixture remain unchanged.

R957 rebuilt the actual native `product_live_adapters` target with
`postgres,skills-db,test-support`: all 22 cases passed, zero failed or ignored,
9.68 seconds of execution. This includes the four reported failures and every
other case sharing the corrected inputs. Its frozen source stayed unchanged;
the complete guarded batch took 229.56 seconds. The log is SHA-256
`bbd3726db06eeb25a1e50e4b578452575ace0544110de2ed7dd872a56ae0a83b`.

R958 then passed the actual
`local_dev_product_auth_entrypoint_redacts_manual_token_submit` case on the
corrected native Facade target: one passed, none failed or ignored, 1.83 seconds
of execution. Its source stayed unchanged; the log is SHA-256
`594499fd67c82227842a1ea2c63c4824d32a671db6d73853c4881a5e60bbdff3`.
The commands and identities are retained in the respective
`target/validation/pr3-product-live-adapters-local-r957/result.json` and
`target/validation/pr3-auth-facade-policy-local-r958/result.json` receipts.
Both batches ended without an owned process group, temporary PostgreSQL process
or postmaster marker. Their final notifications were accepted and received and
the Screen sessions ended. Rustfmt and whitespace checks passed.

R959 passed native Clippy for both changed integration targets with
`postgres,skills-db,test-support` and `-D warnings`. The source remained frozen;
its log is SHA-256
`8b24e696b5f9c99563723d52cf488ac226f37d2e4425a30f21bbdfc750187bb6`.
The final notification was accepted and received and the session ended.

These are the existing scoped adapter, kernel-dispatch and Auth-Facade tests.
They do not certify an ordinary user Recipe workflow, real-model behavior or
the complete v3 cutover. Fresh hosted execution of the corrected fixtures remains
required.
