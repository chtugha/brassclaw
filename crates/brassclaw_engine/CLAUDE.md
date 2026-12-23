# BrassClaw Engine Crate

> **Current status — 2026-10-22:** use [the combined implementation and ownership
> index](../../docs/implementation-status.md) for implemented boundaries, applicable validation and remaining
> work. Earlier dated source observations below are historical where superseded;
> binding contracts remain in force. Implement each shared responsibility in its
> named owning plan, then reuse it here. A source-only/closed check is not public
> activation, deployed support or full-v3 completion.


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

Historical engine-v2 inventory: the thread/capability/CodeAct model below described
an earlier five-primitive consolidation. Its claim to replace Tool/Skill/Extension
is not the v3 component definition. Use the four binding component guides and
Current Monty runtime section for new work; preserve legacy consumers until their
own migration. Capability leases and scoped profiles here are compatibility
mechanisms, not new per-invocation v3 Tool grants.

## Full Architecture Plan

See `docs/plans/2026-03-20-engine-v2-architecture.md` for the 8-phase roadmap.

## Five Primitives

| Primitive | Purpose | Replaces |
|-----------|---------|----------|
| **Thread** | Unit of work with lifecycle, parent-child tree, capability leases | Session + Job + Routine + Sub-agent |
| **Step** | Unit of execution (one LLM call + its action executions) | Agentic loop iteration + tool calls |
| **Capability** | Unit of effect (actions + knowledge + policies) | Tool + Skill + Hook + Extension |
| **MemoryDoc** | Unit of durable knowledge (summaries, lessons, skills) | Workspace memory blobs |
| **Project** | Unit of context (scopes memory, threads) | Flat workspace namespace |

## Current Monty runtime and migration evidence

The application uses verified Monty `v1.0.0` with the local control extension
through [the vendored source contract](../../vendor/monty-control/BRASSCLAW.md).
[Monty integration](MONTY.md) identifies the manifests and independent harnesses.
The historical generic `ResourceTracker` proof lives in
`tests/monty_legacy_tracker`; it is not the production resource API.

Ordinary `skills-db` startup owns one supervised global Monty service before
workers and ingress. Rust transports admitted tasks, hosts the worker and enforces
kernel policy; Python/Recipes sequence execution. Task executing-time accounts,
shared live memory and effective settings revisions have separate owners.
A completed turn releases its task contexts without terminating the global root.
Recorded runtime acceptance is limited; the remaining v3 gates still apply.

## Checked temporal boundaries

Engine records use the shared `brassclaw_host_api::Timestamp` wire contract and
maintained `time::SignedDuration`. Mandatory observations are fallible; callers
obtain them before modifying state, consuming a lease or publishing new dated
metadata. Unavailable clocks are technical failures, distinct from expiry and
authentication. Nonexpiring lease checks do not require a clock. Confirmed
execution results retain their effect custody if an optional observer envelope
cannot be dated; this never authorizes replay. PostgreSQL graduation cursors use
the shared binary timestamp codec and reject invalid rows rather than treating
them as an absent cursor. These boundaries do not change retained worker
selection or qualify a new worker's dump compatibility.

## Build & Test

```bash
cargo check -p brassclaw_engine
cargo clippy -p brassclaw_engine --all-targets -- -D warnings
cargo test -p brassclaw_engine
```

## Module Map

```
src/
├── lib.rs                # Public API, re-exports
├── types/                # Core data structures (no async, no I/O)
│   ├── thread.rs         # Thread, ThreadId, ThreadState (state machine), ThreadType, ThreadConfig
│   ├── step.rs           # Step, StepId, LlmResponse, ActionCall, ActionResult, TokenUsage
│   ├── capability.rs     # Capability, ActionDef, EffectType, CapabilityLease, PolicyRule
│   ├── memory.rs         # MemoryDoc, DocId, DocType (Summary/Lesson/Skill/Issue/Spec/Note)
│   ├── project.rs        # Project, ProjectId
│   ├── event.rs          # ThreadEvent, EventKind (18 variants for event sourcing)
│   ├── message.rs        # ThreadMessage, MessageRole
│   ├── provenance.rs     # Provenance enum (User/System/ToolOutput/LlmGenerated/etc.)
│   ├── conversation.rs   # ConversationSurface, ConversationEntry, EntrySender
│   └── error.rs          # EngineError, ThreadError, StepError, CapabilityError
├── traits/               # External dependency abstractions (host implements these)
│   ├── llm.rs            # LlmBackend trait
│   ├── store.rs          # Store trait (20 CRUD methods)
│   └── effect.rs         # EffectExecutor trait
├── capability/           # Capability management
│   ├── registry.rs       # CapabilityRegistry — register/get/list capabilities
│   ├── lease.rs          # LeaseManager — grant/check/consume/revoke/expire leases
│   └── policy.rs         # PolicyEngine — deterministic effect-level allow/deny/approve + provenance taint
├── runtime/              # Internal store writes + thread messaging
│   ├── internal_write.rs # Internal store writes (the ThreadManager / ConversationManager / ThreadTree / lease_refresh modules were retired in v3 Phase C.7 — the supervised global Monty service owns turn sequencing)
│   └── messaging.rs      # ThreadSignal, ThreadOutcome, signal channels
├── executor/             # Step execution (the retired `ExecutionLoop`/`context`/`compaction` modules were removed in v3 Phase C.7 — turn sequencing belongs to the supervised global Monty service)
│   ├── code_audit.rs             # LLM code-audit gate for Orchestrator (class 10) + Scaffold (class 50) Q1→Q2
│   ├── composition_port.rs       # ComponentPort — composition-facing component fetch facade
│   ├── db_skill_loader.rs        # (skills-db) DB-backed skill loader
│   ├── dynamic_tool_port.rs      # DynamicToolPort — dynamic tool registration facade
│   ├── kohai_port.rs             # KohaiPort — host.kohai_complete LLM gateway facade
│   ├── orchestrator.rs           # Tier-1 Monty orchestrator: prepare_monty_session, assemble_prior_knowledge_with_hint, execute_tier_zero_channel
│   ├── prompt.rs                 # System prompt construction (CodeAct preamble/postamble)
│   ├── scripting.rs              # Tier 1: embedded Python via Monty (CodeAct/RLM)
│   ├── structured.rs             # Tier 0: structured tool call execution
│   ├── thread_context.rs         # Build ThreadExecutionContext from current thread state (pub(crate))
│   ├── tier_zero_orchestrator.rs # TierZeroOrchestrator — facade over the Tier-0 deterministic channel
│   └── trace.rs                  # Execution trace recording and retrospective analysis
├── memory/               # Memory document system
│   ├── store.rs          # MemoryStore — project-scoped doc CRUD
│   ├── retrieval.rs      # RetrievalEngine — keyword-based context retrieval from project docs
│   └── skill_tracker.rs  # SkillTracker — confidence tracking, versioned updates, rollback
└── reliability.rs        # ReliabilityTracker — per-action success rate and latency via EMA
```

## Thread State Machine

```
Created → Running → Waiting → Running (resume)
                  → Suspended → Running (resume)
                  → Completed → Done
                  → Failed
```

Validated by `ThreadState::can_transition_to()`. Terminal states: `Done`, `Failed`.

## Learning Missions (REMOVED in v3 H.5 obsolescence cleanup)

The v1 learning-missions system (`MissionManager`, `fire_on_system_event()`,
`start_event_listener()`, `ensure_learning_missions()`, and the five event-driven
missions — `self-improvement`, `skill-repair`, `skill-extraction`,
`conversation-insights`, `expected-behavior`) plus the `Mission`/`MissionId`/
`MissionCadence`/`MissionStatus` types were dormant v1 routines-reborn code that
was never live-active. They were deleted in the v3 H.5 obsolescence cleanup (engine
mission system in O2.2; `brassclaw_host_api::MissionId` in O2.3). Knowledge
extraction is now handled by the v3 recipe/skill/tool/validation system (Phases
H.6+). `ThreadType::Mission` is retained as dormant API.

## Data Retention: Never Delete LLM Output

Thread messages, steps, and events are **never deleted** from the database. This data (context fed to the model, reasoning, tool calls, results) is the most valuable information in the system. The `Store` implementation uses in-memory HashMaps as a cache backed by the database (via Workspace). "Cleanup" of terminal threads means evicting from in-memory caches to bound RAM — the database rows always stay. `load_thread()`, `load_steps()`, and `load_events()` must fall back to the database on a cache miss.

## External Trait Boundaries

The engine defines three traits that the host crate implements:

| Trait | Purpose | Host wraps |
|-------|---------|------------|
| `LlmBackend` | `complete(messages, actions, config) -> LlmOutput` | `LlmProvider` |
| `Store` | Thread/Step/Event/Project/Doc/Lease CRUD | `Database` (PostgreSQL + libSQL) |
| `EffectExecutor` | `execute_action(name, params, lease, ctx) -> ActionResult` | `ToolRegistry` + `SafetyLayer` |

## Global execution and retained preparation

`orchestrator/global_mode.py` sequences admitted tasks in the already-running
global service. `GlobalMontyOwner` starts it during instance startup;
`GlobalMontyDriver` hands work to it. There is no conversation-keyed lazy VM or
Rust agent-loop fallback. The global root waits for work without polling and
retains its identity across completed turns. Task/conversation/run/attempt IDs
keep history, results, cancellation and replies isolated.

1. Monty requests intent resolution against one coherent approved catalogue.
2. A Match selects a Recipe. IBS pins its exact workflow, typed input layout,
   revisions, associations and implementations; composition prepares executable
   Python and compatible Tool bindings. Runtime data never becomes source.
3. The retained adapter checks the complete source/dependency graph before
   effects, loads qualified definitions without effects, then invokes selected
   exports with typed data. Monty owns intermediate result handoff. Rust binding
   metadata grants no permission; actual Tool dispatch checks current policy.
4. Only an actual No-Match initially uses the explicit model path. Matching/DB
   errors, ambiguity and begun Recipe failures remain distinct. Successfully
   transfer the failure to the repair queue before declaring its associated
   user query No-Match and handing it to Tier 2; retain original effect custody.
5. The selected reply/history workflows complete through their retained host
   ports. Failures retain dispatch/effect evidence rather than replaying effects.
   Completing a task leaves the global orchestrator available for further work.

The supported retained modules are `retained_preload`, `retained_source` and
`retained_recipe`. Their construction/inspection is not component approval.
`PreparedReplSeed` currently shares first-feed compiler code with isolated task
state; complete dependency-chain compilation and full catalogue acceptance
remain implementation work. See [the implementation evidence](../../docs/plans/simplified-v3-implementation.md)
and [the binding plan](../../simplified_v3.md).

## Legacy engine-v2 CodeAct helper interfaces

These helper APIs remain migration surfaces, not an alternative ordinary-chat
loop. Do not extend their old scoped grants or operation approvals as v3
requirements; the binding instance-wide Tool policy applies independently.

For engine v2 prompt surfacing, installed-but-unauthed provider tools (e.g.
`gmail` without an OAuth token) are direct-callable: the engine's auth
preflight raises an `Authentication` gate at execute time, the inline-await
machinery parks the VM, and the OAuth callback delivers the resolved
credential to retry the action. Integrations that need user-driven setup
(`NeedsSetup`, `Inactive`, `AvailableNotInstalled`) are listed under
`Activatable Integrations` and the model installs them by calling
`tool_install(name="<name>")` directly (issue #3533 / PR #3559 — the
hidden gate on `tool_install` from #2868 was removed; the tool's
`requires_approval = UnlessAutoApproved` mediates user consent).

**Context as variables** (not attention input):
- Thread messages injected as `context` Python variable
- Thread goal as `goal`, step index as `step_number`
- Prior action results as `previous_results` dict
- The LLM's chat context stays lean; full data lives in REPL variables

**Tool dispatch**: Unknown function calls suspend the VM → lease check → policy check → `EffectExecutor` → result returned to Python.

**`llm_query(prompt, context)`**: Recursive subagent call. Suspends VM → spawns single-shot LLM call → returns text result as Python string. Results stay as variables (symbolic composition), not injected into parent's attention window.

**Compact output metadata**: Between code steps, only a summary is added to chat context (`"[code output] stdout (4532 chars): The results show..."`) — not the full output. This prevents context bloat across iterations.

**Current resource boundary:** use the actual retained task account, live settings
revision and supervised worker limits. Historical helper constants are not global
Monty defaults. Monty 1.0 has no allocation-count limit; do not introduce one from
the old tracker. Consult [the current host contract](../../vendor/monty-control/BRASSCLAW.md).

## Legacy engine-v2 capability leases

Threads don't have static permissions. They receive **leases** — scoped, time-limited, use-limited grants:

```rust
CapabilityLease {
    thread_id, capability_name, granted_actions,
    expires_at: Option<DateTime>,  // time-limited
    max_uses: Option<u32>,         // use-limited
    revoked: bool,
}
```

The `PolicyEngine` evaluates actions against leases deterministically: `Deny > RequireApproval > Allow`.

## Effect Types

Every action declares its side effects. The policy engine uses these for allow/deny:

```
ReadLocal, ReadExternal, WriteLocal, WriteExternal,
CredentialedNetwork, Compute, Financial
```

## Key Design Decisions

1. **No dependency on main `brassclaw` crate** — clean separation, testable in isolation
2. **No safety logic** — sanitization/leak detection is applied at the adapter boundary (`EffectExecutor` impl)
3. **Event sourcing from day one** — every thread records a complete event log via `ThreadEvent`
4. **Tier 0 + Tier 1** — structured tool calls (Tier 0) and embedded Python via Monty (Tier 1, CodeAct)
5. **Engine owns its message type** — `ThreadMessage` is simpler than `ChatMessage`; bridge adapters handle conversion
6. **RLM pattern** — context as variable (not attention input), recursive `llm_query()`, compact output metadata between steps

## Code Style

Follows the main crate's conventions from `/CLAUDE.md`:
- No `.unwrap()` or `.expect()` in production code (tests are fine)
- `thiserror` for error types
- Map errors with context
- Prefer strong types over strings (newtypes for IDs)
- All I/O is async with tokio
- `Arc<T>` for shared state, `RwLock` for concurrent access
