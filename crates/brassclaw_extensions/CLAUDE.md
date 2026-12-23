# brassclaw_extensions guardrails

## Binding preloadable Skill interface (v3)

A Skill is one Tool-usage pattern with prose and explicitly associated PythonCode
exposing a preloadable function interface. Declare public names/signatures,
private helpers/constants and dependencies. Resolve one approved catalogue
snapshot; pin exact interface/code/association/artifact revisions and export
resolution. Load definitions in deterministic dependency-first order, rejecting
cycles/conflicts and effectful initializers. Invoke the pinned export on demand
with typed data; loading is not an invocation or a new Recipe effect step.

Preloaded code does not automatically enable a Tool. Its matching ToolSkill
binding and current kernel checks still apply before every actual dispatch.
Reusable code and immutable constants may be shared; mutable arrays, defaults,
closures, inputs and results remain isolated per task/attempt/invocation. Running
and resumed tasks keep their selected exports when new revisions activate.
A Skill needs no dedicated Recipe or matching command to exist or be complete.
Many Recipes may reuse the same approved usage. MCP exposure requires a separately
qualified MCP-call Recipe/variant; reference/test workflows do not imply ownership.
MCP tools/list derives from available approved mcp-call-skill-recipes, not raw
Skill rows. Keep the server always running; Kohai connects/advertises to the
provider after final prefix addition just before sending a prompt, then
disconnects that request on the complete answer. Refresh discovery at
startup/restart and qualified Skill/Recipe catalogue changes. Existing calls
keep their advertised contract and normal chat task snapshot.
MCP tools/list gives its exact sentence, variable positions/types, escaping and
valid examples; the model sends the completed command for intent matching.
MCP accepts the completed listed command, opens a new ordinary chat, sends it
as a user message, forwards the correlated chat result and closes the chat.
It accepts no Python and has no direct Monty/IBS/Rust Tool execution connection;
the existing chat ingress, matcher and Recipe runner remain unchanged. No component or
per-call Q1/Q2 is created; only eligible usages are exposed. See [the complete interface contract](../../skills.md#preloadable-function-interface-binding-v3-target).
Selected retained loader/store/runner support is implemented; this contract
does not certify every workflow or the complete migration. See
[the current implementation status](../../docs/implementation-status.md).
Current-source observations and historical step-body examples below must be
migrated to this interface before being accepted as updated v3 implementations.


## Recipe architecture routing

Follow [the binding Recipe authoring contract](../../recipe.md) and root AGENTS.md for
v3 component work. Recipes instruct the orchestrator using reusable Tools,
ToolSkills, Skills and small PythonCode components. One referenced component
per Recipe step; internal PythonCode composition is allowed. IBS pins approved
immutable versions in BuildInstruction at task start, including nested includes;
Recipes reference stable UUIDs without versions. Preserve typed inputs/results
and task state across steps and waits. Replacement versions do not alter active
tasks; current global Tool policy still applies at every dispatch. Older scoped,
source-substitution or fresh-step descriptions below are implementation/legacy
notes, not permission to extend those paths as the v3 target. These requirements
remain subject to the documented runtime implementation gaps.

- Own extension manifest parsing, typed package metadata, capability descriptors, runtime declarations, and the in-memory extension registry.
- Keep manifest and registry responsibilities declarative; installation abstractions and `PgExtensionInstallationStore` also live here. Do not execute tools, resolve authorization, perform network I/O, read secrets, spawn processes, or inspect WASM/script/MCP payloads here.
- Use the actual dependencies in `Cargo.toml`; runtime, host composition, authorization, approvals, networking, live in their owning crates; extension installation persistence is owned here.
- Preserve manifest validation as fail-closed and stable: unknown/invalid capability ids, provider mismatches, malformed paths, duplicate capabilities, or unsupported runtime shapes should not be papered over.
- Keep package roots virtual-path based. Do not introduce raw host paths or product-specific workspace assumptions.
- Native removal originals retain Auth inventory progress through `checkpoint_removal_auth` on the same row, under the existing locks and expected revision. V239 adds a bounded opaque cursor and redacted quarantine, after account cleanup and before Auth confirmation. The Auth owner decodes cursor fields; Extensions must not resolve secrets or settle issuer effects. Pending inventory blocks `AuthOriginalsSettled`; an empty checkpoint still needs that separate confirmation. Confirmed or completed removals cannot reopen progress. Unknown commit acknowledgement requires the same original's readback. This storage support does not connect public tenant-wide uninstall.
- Registry lookups should remain deterministic and side-effect free; callers own trust, visibility filtering, and execution policy.
