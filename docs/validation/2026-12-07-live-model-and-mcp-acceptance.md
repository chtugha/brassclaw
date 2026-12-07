# Actual operator-model and MCP acceptance

The six opt-in live-model cases skipped in R493 now all pass in R545. Each exact
selector ran with `--ignored --exact --test-threads=1`: one passed, zero failed,
zero ignored. No Cargo compilation or new compiler image was needed.

The actual tests cover prepared dispatch/backend retention and live limits,
response persistence before output validation, original accounting recovery
without model replay, independent Kohai/Sempai provider publication, the canonical
model-answer Recipe on the existing global VM, and a real MCP call through a new
ordinary chat and the correlated reply. They use only dedicated temporary native
PostgreSQL instances and the existing operator vLLM endpoint from LOCAL_TEST_ENV.
The first five explicitly select `cyankiwi/Ornith-1.5-9B-AWQ-INT4`; the MCP case
uses its actual first-discovered provider model. Its exact selected model ID is
not printed by the existing test, so this receipt makes no model-specific MCP
qualification claim. Discovery availability alone was never treated as execution.

Execution reused the collected R533 job
`b349e64d-2fd8-43e9-af20-63ae59edc87a` and exact read-only R534 source: test library
SHA-256 `9ffd2d0a53c803fcce4a320750f3e021308f36a42d99f9bc4527f43dc80dcec8`,
worker `1a6676dc50ad4be681cc8266fcc175b4d81a1fee3910f4b43937bcff5ba5e95e`.
Every source/artifact identity is checked before and after the batch. The later
Catalogue-only replay assertion and `skills-db` annotation do not change these
full-feature model paths. R491's exact independent offline encoding environment
and original fixture hashes were checked and reused; nothing was downloaded or
requalified just to repeat that prerequisite.

Actual durations are 5.732, 11.503, 4.257, 7.737, 32.990 and 75.597 seconds in the
order above. Full commands, actual selected names, original manifests, artifact
pins, logs/hashes and per-case PostgreSQL collector logs remain in
`target/validation/b1-live-model-acceptance-20261207-r545/`. Each fixture ended
with no own postmaster marker, temporary-root process or test-process-group
worker. The final notification was accepted and actually received; the Screen
socket ended. The separately intended cross-process Codex worker is not an
independent live-model case and was not invoked outside its owning parent.

This completes these six concrete previously unexecuted native checks. It is not
a whole-suite/CI, installed approval, publication, complete Bob or release claim.
