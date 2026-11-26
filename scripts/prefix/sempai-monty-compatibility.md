> **Current scope / source correction — 2026-11-26 (F101):** Frozen Oniguruma erratum: SUBEXP_CALL enables re-execution of a subexpression, not a captured-text backreference. The upstream RE reference distinguishes subexpression calls (§9) from backreferences (§8). Do not infer Python regex behavior from this flag or modify the vendored reference bytes. Current scope: [implementation-status.md](../../docs/implementation-status.md).

> **Current scope / source correction — 2026-11-26 (F79):** Superseded startup qualification requirement: exact canonical shipped definitions inherit provisioning validation during installation, first start, restart and upgrade; do not rerun component Q1, behavioral fixtures or installed human Q2. Qualify before shipping. Integrity, persistence, supported binding/loading, migrations and live kernel policy remain technical checks. Authored changes and their supported review-queue recovery retain their own approval requirements; historical E01 results remain unchanged. See [implementation-status.md](../../docs/implementation-status.md) for current scope.

> **Current scope / source correction — 2026-11-26 (F74):** Frozen reference erratum: object is available as a type, is not directly constructible and provides no class inheritance support here. The old blanket NameError claim is superseded in this consumer. Do not infer the full CPython object model; preserve the frozen originals. See [implementation-status.md](../../docs/implementation-status.md) for current scope.

> **Current scope / source correction — 2026-11-26 (F73):** Frozen reference errata: itertools.chain has GenericAlias support in the vendored type implementation. Open files keep heap-backed read buffers and positions while not retaining native OS file handles. “No native handle” must not be read as “no file state.” Preserve original reference bytes and pins. See [implementation-status.md](../../docs/implementation-status.md) for current scope.

> **Current scope / source correction — 2026-11-26 (F72):** Frozen reference errata: print accepts the supported stdout/stderr streams; it is not unrestricted file output. The actual builtin module registry contains copy and time although the sys metadata inventory omits them. Metadata alone is not a complete availability test. Preserve pinned originals; qualify any product-profile expansion separately. See [implementation-status.md](../../docs/implementation-status.md) for current scope.

> **Current scope / source correction — 2026-11-26 (F70):** Frozen Monty reference erratum: general locals() exists and obtains vm.locals_dict. This does not establish CPython-compatible visibility of active comprehension target variables; that narrower divergence remains unqualified. Keep the original reference bytes/manifests and distinguish interpreter capability, dynamic execution and the accepted product profile. See [implementation-status.md](../../docs/implementation-status.md) for current scope.

# Monty language and BrassClaw execution compatibility

## Authority and version identity

The official source package is Monty v1.0.0 at commit
85c5d1f6bef038405cfc40a4eed94806e303567e. Complete documentation originals and
licensing remain in monty-reference/v1.0.0. Selected whole documentation units are
reference data, not permissions or executable components. API documentation
templates are not complete rendered API references; consult actual registered
signatures and pinned implementation where a template contains only directives.

BrassClaw currently vendors 1.0.0-brassclaw.control.7. Its ExecutionControl/task
accounting and global orchestration are BrassClaw extensions, not generic upstream
session APIs. Check the actual selected runtime, ABI and host adapter before using
a feature. Older status passages are dated observations; the current host evidence
and binding authoring contracts take precedence over historical implementation gaps.

## Four distinct authoring contexts

1. **Host embedding examples.** Upstream quickstarts create Monty hosts, sessions
   or pools in Python, Rust or JavaScript. Those calls belong to the embedding
   application. Never paste host setup, callback registration or pool lifecycle
   into a BrassClaw PythonCode component or treat it as a registered Tool.
2. **Preload definitions.** A reusable PythonCode/Skill interface declares its
   exported names/signatures, private helpers/constants and exact dependencies.
   Loading defines those functions; it does not invoke them, call a Tool or need
   a module-level result assignment. Resolve/pin the reviewed association and
   dependency-first exports. Mutable inputs, defaults, closures and results stay
   isolated per task/attempt/invocation; only immutable reusable definitions may
   be shared. An executable example inside prose is not that association.
3. **Invocation bodies.** The selected caller invokes an already pinned export
   with typed data and captures its return value. A standalone invocation-body
   example uses step-local inputs["name"] and assigns its actual return to result;
   that call site is not a preload-only definition or a reusable export by itself.
   Declaring a helper or promising its result does not invoke it. Each real Tool
   call needs its matching prepared ToolSkill and the kernel's current policy.
   Do not create another Monty VM, pool, event loop or agent runner in the body.
4. **Recipe authoring.** A Recipe is ordered persisted workflow metadata, not an
   embedding script or a pasted invocation body. Use recipe.md's actual
   knowledge/stepnumber schema, one stable component UUID per step, typed input
   bindings and explicit completion. Rust-channel binding executes nothing;
   the following matching executable step invokes the selected usage. Independent
   Tool calls remain separate steps under the documented exception rules.

The compiler boundary is separate from these authoring contexts. An offline
adapter is ordinary host Python; its installed dependencies and collection access
are not guest capabilities. The installed shared source compiler instead runs
pure PythonCode stages in a Recipe through Monty, with separate registered hash
and retention usages. Neither path authorizes generated code to use host files,
network, subprocesses or SDK methods. Normal Generate must use its accepted design;
source collection and provider-assisted redesign are separate declared workflows.

Upstream feed_run(inputs={...}) supplies named values from the embedding host.
BrassClaw's inputs mapping is its own binding contract. Passing a callable as input
does not register a Tool. A name or quoted call in documentation proves neither
binding, retained implementation identity, compatibility nor global permission.

## Supported language is a subset, not all CPython

Read the pinned language, builtin and module limitations before emitting code.
Use small data-oriented functions, exact type/presence checks, finite containers,
explicit returns. Only standalone invocation bodies capture a module-level result;
preload definitions remain effect-free until their selected caller invokes them.
Do not assume all stdlib packages or
all methods of an available module exist. Third-party packages are unavailable in
the sandbox. Host dependencies installed for the compiler are not sandbox imports.

Unsupported constructs include inheritance/metaclasses, generator functions/yield,
match statements, method decorators such as property/classmethod/staticmethod,
del statements, exception groups and async-for/async-with. Generator expressions
and several iterable builtins materialize eagerly; unbounded input can exhaust
memory. Use the pinned limitations for precise behavior rather than CPython habit.
Simple classes being supported does not grant arbitrary host object access.

Annotations/type-check success are not recursive runtime validation or proof of
behavior. Check actual input/result contracts, boolean versus integer, missing
versus null, bounds, extra fields and complete invalid outputs. CPython probes and
AST checks are separate evidence from actual Monty execution and production Q1.

## Policy is stricter than upstream capability

Upstream Monty has restricted eval/exec and host-mediated filesystem mechanisms.
BrassClaw authored PythonCode forbids eval/exec, direct open, os/subprocess imports
and unapproved I/O. Do not describe these as generally absent from Monty; describe
them as forbidden by this authoring contract. Obtain I/O through registered Tools.
Upstream mounts, OS callbacks and lazy external_lookup are embedding examples,
not permission to add arbitrary paths/callbacks or replace host handlers.

Independent Tool calls belong to separate Recipe execution steps. Upstream examples
that use asyncio.gather do not override that rule or prove concurrency support in
the selected host. Only the documented directly dependent chain exception applies,
with every binding covered. Binding executes nothing and grants no permission;
current global Tool policy is checked independently before every actual dispatch.

## Transport and resource behavior

Cross-host data is not ordinary shared Python memory. Containers can cross as
copies; unsupported/cyclic/deep values can have lossy upstream conversions. Emit
the supported finite typed data boundary only; reject unsupported raw values before
lossy stringification and validate converted results. A genuine string containing
a repr/depth-limit marker or Python source remains string data when its declared
schema and transport grammar allow it; do not blacklist the string's contents.
Never depend on object identity or mutation propagating across host calls. Rust
transport limits can be stricter than upstream Python/JS limits. Resolve the
selected adapter's acknowledged frame/value/shape limits; the private paths
observed with 64 MiB frames and depth 64 are not universal limits for every native
primitive or future revision. Do not substitute an upstream 256 MiB allowance or
claim that saving a new setting proves effective runtime uptake.

Upstream feed/turn execution clocks exclude host waits; they are not automatically
one cumulative BrassClaw task budget. The BrassClaw task account persists consumption
and effective settings across steps/waits/retries. Global heap policy and physical
worker backstops are distinct. Monty 1.0 removes allocation-count limiting; legacy
persisted allocation settings still need their explicit supported migration,
not silent deletion/ignoring. Never invent unsupported runtime fields or reset
consumed time to get around a limit. Finite execution does not bound external
callbacks: their technical timeouts/cancellation still apply.

Upstream terminal memory/time failures can leave session heap state untrustworthy.
Do not continue a damaged global interpreter or silently create a per-chat fallback.
Fence stale execution and reconcile recorded effects before supervised replacement;
ordinary task cancellation must not discard unrelated global tasks. The exact
selected control extension determines whether a task-scoped failure is contained.

## Snapshots, retained bindings and retries

A dump must come from a trusted compatible producer with verified integrity.
Interpreter bytes are not approval, authentication or a durable effect ledger.
Use BrassClaw's supported continuation records to retain exact selected component/
Tool artifacts, inputs, results, claim/attempt fences and confirmed/unresolved effects.
Neither restored memory nor a timeout establishes that no external effect happened.
Never replay a whole Recipe or a completed operation after an output/reply failure.

Upstream host proxies can dispatch by the current mapping for a name. BrassClaw
must retain exact selected implementation/adapter identity while rechecking the
same Tool's live global policy across aliases. Do not hot-swap latest code under a
name used by a retained task. Source documentation cannot establish these runtime
guarantees; report unsupported runner/store contracts explicitly.

## Evidence before claiming a component works

Check the actual schema, parse/type behavior, pure logic behavior in the pinned
Monty host and registered binding path as separate gates. Passing only JSON, AST,
CPython or a model's own review is insufficient. Bundled system_seed components use
installation-owned structural/behavioral/integrity qualification without additional
installed-instance human Q2. Post-installation authored components use Q1, behavioral
evidence and human Q2. Labels alone never convert a draft into a trusted seed.

## Preloaded Skill exports versus invocation bodies

The current skills.md contract defines a preloadable Skill function interface.
Preload qualified definitions and immutable constants in pinned dependency-first
order, without Tool/model/I/O calls or effectful default expressions. Declare
public names/signatures, implementation symbols and private dependencies. Functions
return typed results; the invocation boundary calls the selected pinned export and
captures its return as the step result. Loading a definition is not invocation.
A definitions-only preload artifact is not an incomplete invocation body.

Standalone step-body tests that require module-level result are a different artifact
kind. Do not apply their result-assignment gate to a preload-only artifact or move
Tool calls into preload to satisfy it. Conversely, a standalone called-helper draft
is incomplete when it only defines a function without invoking it. Select the
validator and executable shape from the actual trusted artifact/runner contract.

A complete Skill needs no dedicated Recipe or matching command. Only intended MCP
exposure requires a separately qualified MCP-call Recipe/variant. Test and consuming
workflows remain separate from Skill definition and MCP publication.
MCP tools/list supplies the exact command sentence, variable types/positions,
escaping and examples. MCP accepts the completed listed command, creates a normal
chat and sends that command as a user message. Ordinary chat ingress, matching and
Recipe execution produce its correlated response; MCP forwards it and closes the
chat without deleting evidence or replaying pending work. MCP accepts no executable Python payload
source and has no direct Monty/IBS/Tool execution connection. Invocation creates
no component or per-call Q1/Q2. Prepared bindings and live policy govern dispatch.
Pinned export resolution, isolated mutable defaults/closures/arrays and retained old
versions require real loader/store/host acceptance; upstream function support alone
does not implement them. Do not invent export fields in existing Recipe INSERTs.
