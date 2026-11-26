---
name: trace
description: Trace a data flow or bug through the BrassClaw codebase end-to-end
metadata:
  user-invocable: true
  disable-model-invocation: true
  argument-hint: <symptom or feature name>
---

# Trace an actual product path

Resolve the reported entrypoint, feature configuration, admitted task/attempt and
original result before drawing a flow diagram. Use root AGENTS.md and the current
implementation index to distinguish supported v3 paths from compatibility code.

For ordinary postgres/skills-db work, begin in
`crates/brassclaw_reborn_composition/src/runtime.rs`: it constructs the global
Monty owner and `GlobalMontyDriver`. Follow the actual task catalogue, pinned
preload export and typed handoffs, then the supported host/dispatcher/kernel
boundary. Current global Tool policy applies at dispatch. A legacy `default.py` /
`__execute_action__` sketch is not the ordinary v3 trace.

Inspect only actual definitions and callers. Start with these existing files:

- `crates/brassclaw_reborn_composition/src/global_monty_driver.rs`
- `crates/brassclaw_reborn_composition/src/global_task_factory.rs`
- `crates/brassclaw_reborn_composition/src/installed_monty_catalogue.rs`
- `crates/brassclaw_host_runtime/src/first_party.rs`
- `crates/brassclaw_engine/src/memory/retrieval_source.rs`

For events, identify the owning typed source log under the gateway-event rules;
not every event belongs to Engine. Frontend assets live in
`crates/brassclaw_webui_v2_static/static/js/`. Correlate original task/attempt,
input/result identities and persisted observations rather than assuming that
source existence proves execution or external delivery.

Report the verified file/line chain, transformations, failure/effect boundary,
observed evidence and remaining uncertainty. Follow the development policy for
any necessary check; this tracing entrypoint does not authorize external posting
or bypass kernel, data-isolation or Screen rules.
