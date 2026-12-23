# PR 3: packaged catalogue startup allocation

The normal-production-linked `webui_v2_e2e` target aborts with a native stack
overflow before ingress opens in R1105. Boxing its runtime and harness callers
alone still aborts in R1107. The actual crash stack reaches packaged catalogue
installation through `global_monty_startup::start` and `build_reborn_runtime`.
Their simultaneously nested ARM64 poll frames reserve 976,800 and 600,992 bytes.
The small JSON rule at the abort site is not evidence of recursive input growth.

`InstalledMontyCatalogue::boot` now constructs and returns the installation
future behind a non-inlined boxed constructor. This moves the large construction
temporary out of its caller's poll frame. It retains the same installation
future, task-local validation-transfer boundary, await order and runtime owner.
It adds no task, VM, approval path, stack-size setting or timeout allowance.
Canonical component bytes and installed validation provenance are unchanged.

R1108 builds the actual normal Composition library and complete remaining public
HTTP target with the default test profile (`opt-level=1`, assertions and overflow
checks enabled), `postgres,skills-db,test-support`, and four build jobs. Both
actual cases pass, with zero failures or ignores:

- `webui_v2_http_happy_path_with_builtin_tool_call`
- `webui_v2_http_list_automations_uses_composed_runtime_facade`

Strict affected integration Clippy and formatting pass. Compiler inputs remain
unchanged during the batch; its own processes and PostgreSQL instances settle.
The final Screen notification is received and the socket ends.

Actual executable SHA-256:
`072e55973c6af617420cc41b68e62003e0208be55937885ac0e1f3cad595a2b8`.
Disassembly of this executable shows the same two startup poll frames now reserve
33,536 and 74,640 bytes. The before/after prologues and execution result remain in
`target/validation/pr3-catalogue-startup-native-r1108/` and the preceding R1107
diagnostics. Failed executables and orderly shutdown receipts are retained.

This establishes native public HTTP startup and those two workflows. The separate
Gmail OAuth case uses the preceding startup owner; its receipt identifies that
scope. Full PR CI and other product workflows remain separate acceptance gates.
