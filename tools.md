# Tool definition and authoring instructions — final v3

> **Current status — 2026-10-23:** use [the combined implementation and ownership
> index](docs/implementation-status.md) for implemented boundaries, applicable validation and remaining
> work. Earlier dated source observations below are historical where superseded;
> binding contracts remain in force. Implement each shared responsibility in its
> named owning plan, then reuse it here. A source-only/closed check is not public
> activation, deployed support or full-v3 completion.


## Shipped validation is transferred at installation — binding, 2026-11-15

Components shipped with BrassClaw are reviewed and validated before provisioning.
Installation, first startup, restart and upgrade MUST inherit that validation for
those exact canonical shipped definitions; they MUST NOT run component Q1,
behavioral qualification, test fixtures or per-instance human Q2 again. Creating
the shipped rows in an empty database is installation, not new authoring. Missing
instance-local qualification history MUST NOT trigger requalification.

The existing installation owner retains the exact shipped revisions, associations,
dependencies and artifacts, and records validation transferred from provisioning.
Transfer records MUST identify their origin and MUST NOT claim tests executed on
the installed instance. Package integrity, correct persistence, supported binding/
loading, migrations and current kernel Tool policy remain technical checks.
Stored `source`/`system_seed` labels alone do not establish shipped provenance:
only definitions selected by the canonical packaged constructors use this path.
Installed operator edits and additions retain their authored Q1/behavior/human-Q2
requirements. Upgrades preserve authored overrides and old running-task pins.

Development/release qualification remains available as an explicitly invoked test
workflow outside ordinary startup. Existing test results and immutable historical
records retain their original meaning. This instruction supersedes older wording
that puts shipped-component behavioral qualification before instance readiness,
including B1-05 and the development skill; qualification belongs before shipping.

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
per-call Q1/Q2 is created; only eligible usages are exposed. See [the complete interface contract](skills.md#preloadable-function-interface-binding-v3-target).
Selected retained loader/store/runner support is implemented; this contract
does not certify every workflow or the complete migration. See
[the current implementation status](docs/implementation-status.md).
Legacy step-body implementations must be migrated to this interface before
being accepted as updated v3 implementations.


This guide defines a BrassClaw Reborn v3 **Tool**, its relationship to the
component library, and the requirements for creating, binding and invoking it.
MUST means required. The final architecture is the target contract, not a claim
that every existing store, host adapter or production dispatch path implements it.

Read [recipe.md](recipe.md), [skills.md](skills.md),
[simplified_v3.md](simplified_v3.md), [AGENTS.md](AGENTS.md) and
[the development policy](docs/development-policy.md). Recipe and Skill authoring
contracts remain authoritative for their respective components; simplified v3
controls the final authorization and global-orchestrator model.

For development, apply the policy's bounded work packages: inspect actual
interfaces/callers, implement connected changes, self-review the relevant diff,
then run the smallest sufficient validation batch. Reuse current source knowledge
and applicable evidence; do not repeat a full-library inventory or stack builds,
tests and broad lint after each edit. Early checks are appropriate for a concrete
unresolved question. Required real behavior, integrity and activation evidence
remain mandatory; a local draft need not already be activated to be reviewed.

[The built-in archive](docs/archive/builtin_stuff_v3.md) supplies useful examples
of Tool/ToolSkill/PythonCode/Skill/Recipe stacks. It is historical material.
Do not copy its signatures, permission labels, effect labels, Tier-0 shell
examples or JSON diagrams as proof of the final contract or current behavior.

## 1. Exact definition

**A Tool is a registered Rust-side primitive that performs one declared operation
when the Orchestrator invokes it through the supported host boundary, then
returns a result, a classified failure, or an explicitly supported wait/handle.**

Its durable component definition is **class 0**, stored today in `reborn_tools`.
That definition identifies the capability, parameters, effects and technical
requirements. The corresponding registered Rust implementation performs the
operation. A database row alone is not executable Rust and cannot install a
callable merely by describing one.

A Tool provides the system capability: access a permitted file, make a permitted
HTTP request, execute a sandboxed process, or perform another registered host
operation. Its implementation may use other infrastructure or communicate with
an external service. The Rust Tool/adapter remains the kernel-controlled boundary;
a remote service or its text output does not gain orchestration authority.

A Tool is not a Skill, ToolSkill, Recipe, PythonCode snippet or autonomous agent.
It does not choose the user's workflow, advance Recipe steps, reinterpret Skill
prose, resolve missing task goals or invent follow-up actions. The Orchestrator
owns that sequencing. A Tool may have deterministic internal parsing, validation,
I/O and implementation logic needed for its declared operation; those internals
are not a second agent loop.

Some reusable primitives have an explicit operation selector, such as the JSON
Tool's `parse`, `query`, `stringify` and `validate` operations. That does not
require a new Tool for each usage. Each selected operation must have a concrete
input/result/effect contract; distinct usage patterns belong in Skills and
PythonCode, and multi-step workflows belong in Recipes.

## 2. Keep the component roles separate

Use [the cross-guide ownership table](recipe.md#ownership-across-the-four-guides)
for record placement and [the dependency directions](recipe.md#dependency-edges-and-canonical-recipe-links)
for the retained graph. Reverse inventories of compatible usages are catalogue
links, not mandatory native-to-Skill/Recipe execution dependencies.

The intended library contains Rust Tools, many ToolSkills, many Skills, very
many small PythonCode components, and Recipes that connect them to achieve goals.
The goal is reusable, editable behavior with clear steps, not fewer Recipe steps
or a dedicated Rust workflow Tool for every task.

| Component | Exact role | What it does at runtime |
| --- | --- | --- |
| Tool, class 0 | Registered Rust primitive plus durable definition | Performs the declared operation after an authorized dispatch |
| ToolSkill, class 13 | Rust-side IBS binding descriptor: Tool identity, parameters and technical binding requirements | Prepares availability; executes nothing and grants no permission |
| Skill, classes 1–3 | One Tool usage: prose plus explicitly associated preloadable Python functions | Its code implements the usage; prose can guide explicit Tier-1 reasoning |
| PythonCode, class 22 | Small reusable executable component, Tool-calling or pure logic | Monty executes it; Tool calls cross `host.<name>(...)` |
| Recipe, class 21 | Ordered instructions, component inventory, bindings, result flow and completion | IBS assembles instructions; Monty sequences their execution |
| ExtensionCatalogue, class 23 | Domain overview and Recipe inventory | Supplies domain context, not dispatch authority |

**Tool and ToolSkill are on the Rust side.** The Tool performs the primitive;
the ToolSkill tells IBS how to prepare its binding. A ToolSkill is descriptor
data, not another Rust executable to compile. Several ToolSkills or Skills may
reuse the same Tool when their binding/usage contracts differ.

**A Skill is not prose-only.** Its prose and associated class-22 code form one
usage unit even when stored in separate rows. Prose code examples are not
implicit executable entry points. A dependent-chain PythonCode exception does
not turn a multi-Tool workflow into one leaf Skill.

## 3. Identity, implementation, binding and permission are different

Never treat one of these facts as proving the others:

| Fact | Meaning | Does not establish |
| --- | --- | --- |
| A Tool UUID exists | A durable component identity exists | Implementation, registration, approval or permission |
| A name/description exists | Humans can identify its purpose | An executable entry point or a unique revision |
| A `capability_id` exists | A dispatch identity names a capability | That the selected implementation is loaded and compatible |
| An implementation compiled | A Rust artifact passed the build | Behavioral correctness, Q1/Q2, activation or permission |
| A handler is registered | The host can resolve a capability implementation | Approval of its component/usage combination or permission to call it |
| A ToolSkill is bound | The task has the declared callable binding | Execution or a permission grant |
| A component is approved | Its reviewed version may enter the approved library | That current global Tool policy allows a dispatch |
| The Tool is globally allowed | The current permission decision permits it | Valid inputs, external authentication, technical access or freshness |

The **stable UUID** identifies the Tool component. Its **immutable revision and
checksum** identify the selected definition. The executable needs its own retained,
verified artifact/handle identity; a metadata checksum does not prove which bytes
will execute or that they are approved and loaded.
The **capability ID** identifies the dispatch surface; the **Python callable**
identifies the exposed host function. Map these explicitly; do not guess a
callable by stripping a prefix from a capability ID.

**Global policy follows the stable Tool identity across versions.** The trusted
registration/policy mapping must associate every retained version's capability
ID and host callable, including aliases, with that same Tool UUID. Before every
dispatch, resolve the selected implementation through this mapping and apply
the current global rule for that Tool plus the applicable technical constraints.
Blocking the Tool blocks dispatch through all its retained versions and aliases;
renaming a callable or changing a capability ID must not create a fresh allow
decision or preserve an old one. An absent, ambiguous or conflicting mapping
fails closed. Do not reuse an identity for an unrelated primitive.

This is a target identity contract, not a new persisted schema or a claim that
the current authorizer is UUID-keyed. Current policy infrastructure uses
capability IDs; its supported mapping must enforce the same global decision for
all dispatch identities of one Tool. Updating a version must preserve that
mapping while old tasks/checkpoints retain the version.

For example, the archive identifies `builtin.read_file` as the capability and
shows `host.read_file(...)` as the Python call. Those are related names, not
interchangeable namespaces. The supported adapter/registration must establish
that relationship. Names and IDs used in archive examples must be resolved to
actual component UUIDs and selected implementations before execution.

## 4. What happens on a matched Recipe

1. Intent matching selects the Recipe variant and input layout.
2. IBS reads one consistent activated, approved catalogue snapshot. It resolves
   the Recipe, variant, exact `step_link`, selected steps, inputs, Tools,
   ToolSkills, Skills, PythonCode and their transitive dependencies.
3. IBS checks structured contracts, own A approvals or exact S/legacy usage evidence
   and implementation availability. It records the selected UUID/revision/checksum
   manifest and approval identifiers in the ephemeral BuildInstruction.
4. A `knowledge:"rust"` component step references exactly one ToolSkill UUID and
   prepares its Tool binding. **No Tool operation happens at this step.**
5. Its immediately following matching `knowledge:"orchestrator"` component step
   references exactly one PythonCode UUID. Composition preloads the selected
   definitions without effects; Monty invokes the pinned export with typed inputs.
6. When Python calls `host.<tool>(...)`, the kernel checks current global policy,
   technical constraints and the task/run/attempt's execution validity before
   the actual operation. A bound or approved Tool can still be denied.
7. The selected Rust implementation performs the declared operation. The host
   returns its result/failure through the supported adapter. Monty validates
   results and keeps the needed data in this Recipe's execution context.
8. Monty decides the next Recipe step, supported wait/resume action or completion.
   Rust does not independently advance the Recipe or reinterpret its goals.

These steps describe the required preparation/dispatch contract, not proof that
all compatibility paths enforce it. `channel` is conceptual notation; persisted IBS
schema uses `StepDescriptionEntry.steps`, `stepnumber` and `knowledge`; follow
[recipe.md, section 7](recipe.md#7-emit-the-actual-persisted-ibs-schema). Do not
insert a diagram as database JSON or invent `type:"llm"` in that persisted enum.

Pure-logic PythonCode makes zero Tool calls and needs no fictional Tool binding.
Tool-calling PythonCode normally makes one call. Independent dispatches require
separate executable steps, including calls hidden inside internal code includes.
Recipe.md's dependent-chain exception requires an explicitly supported,
qualified path covering every call and effect boundary. The current ordinary
retained runner permits one bound Tool dispatch per executable step and rejects
additional calls. Use separate binding/execution pairs on that path; a prose
exception cannot extend its dispatch support.

## 5. Global authority and technical enforcement

### Current global Tool policy applies before every dispatch

The instance-token operator administers supported instance functions without
additional user, tenant, project or feature-role checks. Tool permission is the
current **instance-wide allow/block setting and supported technical parameters**.
It is not an invocation-, operation-, run- or attempt-specific approval lease.

The kernel MUST enforce that effective policy before every actual Tool dispatch
in Tier 0, Tier 1 and Tier 2, including validation/component-creation workflows
and permitted retries. Binding-time availability or a previous permission check
cannot replace this check. A Recipe, LLM, ToolSkill or approved version cannot
turn a globally blocked Tool into an allowed call.

Missing, invalid or unavailable policy must not be treated as permission.
Prepared work must be admitted against the effective policy at the actual
execution boundary; do not use a stale cached setting to authorize a later call.
A block published before the next dispatch prevents that dispatch's effects.

A policy change does not retroactively undo an already completed effect. An
already running Tool call is handled according to its real in-flight status and
supported cancellation contract; do not assume it was prevented or reissue it
because the setting changed. Distinguish dispatch admission from completion.

### Approval and execution validity remain separate

Changed authored component versions require their own Q1/behavior/human Q2,
not an additional exact-version combination approval in the successor target.
Skill/code functions are reviewed together; already approved Tools/ToolSkills
are prerequisites. S keeps exact usage qualification after Tool, then ToolSkill,
then Skill/code, outside the normal authored queue. See
[the approval contract](skills.md#own-functional-approval-and-successor-compatibility).
Today's exact authored readers remain until connected cutover. Approval occurs before
activation. It is not another per-call Tool-permission gate, and Tier-0 startup
must not ask an LLM to reapprove semantics. Trusted first-party system bootstrap
uses its distinct integrity-checked path; authors cannot bypass Q2 by setting
`source: system`.

Conversation/message/run/invocation/attempt identifiers still identify the
correct inputs, replies, cancellation, state, idempotency and audit records.
They do not grant Tool permission. A stale or cancelled attempt cannot start
new effects or post a stale reply even when a Tool is globally allowed.

External-service authentication, sandboxing, filesystem/network restrictions,
secret resolution and resource limits remain mandatory. Removing legacy scopes
or operation approvals is not permission to remove these boundaries. Paths,
account IDs or other business data can remain technical/function inputs without
becoming a user/project-role authorization system. Keep credentials and claim
secrets out of model-visible or ordinary Recipe state.

Effect classifications describe what the Tool can do and which technical
constraints apply. They do not introduce a new `Ask` permission or automatic
per-operation approval. An archive row's `Permission: Allow` is not the current
operator's global setting. Historical `PermissionMode::Ask`, scoped grants and
approval leases are legacy implementation until the coordinated cutover.

## 6. Define a Tool's contract exactly

Before implementing or registering a Tool, complete this authoring specification:

```text
Stable Tool UUID (allocated/resolved through the supported component path):
Name and one-sentence primitive purpose:
Capability ID and exact Python host callable/adapter mapping:
Immutable revision/checksum and implementation artifact/handle:
Supported operation(s), if a selector is used:
Inputs: required fields, exact types, defaults and permitted extra fields:
Nested object/list shapes, nullability and numeric/transport bounds:
Registered parameter schema and implementation-side validation:
Successful result type/fields, including empty/null results:
Error representation, classifications and completion certainty:
Effects for each operation, including external writes/process/network access:
Technical filesystem/network/secret/auth prerequisites:
Resource limits, deadlines, output bounds and cancellation behavior:
Read-only/idempotency/deduplication evidence and retry restrictions:
Registration/loading/activation path and supported runtime/ABI:
ToolSkills and Skill/PythonCode usages reusing the primitive:
Verification Recipe/intent variants and tier requirements:
Observed behavioral evidence and remaining implementation gaps:
```

This is a design record, not the fields of a new database constructor. Use the
actual supported stores and extension/host registration contracts. An unknown
ABI, loading route or unverified callable is a blocker to claiming the Tool is
usable; it is not solved by a prose name or a successfully compiled library.

### Input and result rules

- The Tool's registered parameter schema and Rust implementation must agree on
  names, required values, operation-specific arguments, types, defaults and
  extra-field policy. If the declared schema forbids an argument, the adapter
  must not silently pass it through as supported input.
- Skill usage contracts may restrict the primitive further, for example requiring
  positive line numbers although a backend accepts zero. The usage restriction
  must be validated before dispatch. Do not broaden it based on backend behavior.
- Use skills.md's recursive value schemas for usage inputs, results and computed
  arguments. These are distinct from a Tool's registered JSON Schema representation;
  validate the correspondence rather than pasting one format into the other.
- Check integer representability at the Monty, transport and Rust boundaries.
  JSON numbers do not guarantee arbitrary-precision or exact floating-point
  transport. Reject booleans as numeric arguments, unexpected coercions,
  overflow, nonfinite numbers and values outside the approved profile.
- Runtime arguments are typed data. `%` belongs to intent templates;
  `{{vars.name}}` is recipe.md's whole-value metadata reference; Python consumes
  the retained step-local `inputs["local_name"]` mapping or declared positional
  export arguments. None is permission to substitute uncontrolled text into source.
- Validate known required inputs before effects and concrete computed/prior-result
  inputs when they become available. Runtime outputs must satisfy the successful
  primitive/adapter contract at that boundary. The usage may transform a successful
  payload and must validate its export return against the separate usage result
  contract before Recipe consumption. Follow
  [skills.md's result boundaries](skills.md#result-ownership-and-validation-boundaries);
  output validation after an effect never authorizes replay. Defaults do not
  repair bad outputs.
- Distinguish the primitive payload, selected adapter envelope and any legacy
  `host.run_program` wrapper. Do not assume every Tool returns `{ok, result}` or
  that a truthy error object means success. A valid empty/null result is not
  necessarily a failure.
- Report actual completion certainty. A timeout or lost response may mean the
  effect completed. Do not label such an outcome confirmed-no-effect without
  trusted evidence or hide it behind an automatic retry.

### Effects and implementation grain

Declare effects conservatively for the actual selected operation. Read-only
metadata cannot cover an implementation that writes, launches a process or
sends a mutating external request. Existing `effect_type` strings and Rust
`EffectKind` are different representations; inspect their actual mappings.
Do not invent a universal effect enum from archive labels.

A primitive can have internal atomic/transactional logic, error handling and
technical cleanup. Multi-operation user workflows and follow-up Tool calls belong
to Recipes. Do not hide search/read/transform/write/reply sequencing in a new
Rust Tool merely to reduce Recipe steps. Rust still owns VM hosting, transport,
startup, kernel checks and technical supervision; those infrastructure duties
are not autonomous task planning.

## 7. Immutable implementations and live settings

Recipes and reusable Skill associations reference stable component UUIDs without
version numbers. At task start IBS selects the newest activated, approved versions
from one consistent catalogue snapshot and pins the complete workflow/dependency
manifest. No independently racing lookups of Tool metadata, ToolSkills or code.

For the exact selected Tool version, retain both its immutable definition and
its executable implementation handle/artifact. Pinning a metadata checksum while
loading a mutable file or looking up the latest handler under the same name does
not preserve the Tool version. Registration must resolve the retained artifact
with a compatible supported ABI/runtime. Required version/artifact storage and
loading across incompatible upgrades remains open; selected retained native
paths already exist. Use the status index and actual registration owner rather
than rebuilding completed retention infrastructure or claiming universal support.

Running/suspended tasks, child execution, retries and checkpoint restoration use
that original selection. New tasks use the new activated selection. Replacement
does not invalidate, overwrite or delete the original or require new approval
of its old combination merely because a replacement exists. Retain versions,
association approval records and artifacts while tasks/checkpoints need them.

The task manifest establishes selection, not approval. A changed Tool needs its
own real primitive/artifact/behavior review and compatibility with all still-needed
consumer contracts; unchanged consumers keep their approvals. Reuse old consumer
fixtures as successor evidence without new consumer Q1/Q2. Publishing is one
existing catalogue-owner transaction/CAS over the needed contracts and concurrent
changes. S additionally retains exact usage records for changed selections; the
usage closure does not approve the primitive or binding on their own behalf.
Retain historical exact authored profiles until qualified successor readers exist.
No universal artifact GC or compatibility engine is claimed implemented.

**Pin code and contracts; read policy/settings live.** Current global Tool
permission and supported technical settings are checked independently before
every dispatch, including a retained old Tool version. Expose desired/effective
settings through the supported operator path. A valid settings edit must not
require replacing the global orchestrator or changing task code to become
operative; do not silently claim an incompatible setting was applied.
A live change cannot rewrite the task's pinned schemas, fixed selectors or code.
Effective technical restrictions and retained usage bounds both apply: tighter
limits may refuse a call, while larger limits do not broaden the approved usage.
An incompatible retained adapter must fail explicitly rather than select a
newer handler or reinterpret data to fit the setting.

## 8. Retries, waits, cancellation and completion

Follow [skills.md](skills.md)'s exact failure contract. `max_attempts` is a positive
integer including the initial dispatch; counts survive waits and worker reclaim.
A retry requires declared eligible outcomes plus verified read-only or durable
idempotency-key/deduplication evidence for the exact usage. Preserve the same key
and arguments for deduplicated recovery, and check live policy/freshness again.

A confirmed transient failure with no effect differs from unknown completion.
Unknown completion can be retried only under the explicitly approved safe
contract; otherwise stop or use an explicit reconciliation Recipe step. Never
replay completed effects because validation, another step or reply posting failed.
A new worker attempt does not make an old operation safe to replay.
The broader failure declaration is a target contract, not proof of execution
support: the current ordinary retained runner requires `stop` with
`max_attempts: 1`. Enabling retries needs the supported durable invocation/evidence
adapter and qualification described in
[skills.md](skills.md#exact-failure-and-retry-contract); do not add an adapter-side
retry that bypasses logical counts, live policy or effect custody.

Long-lived work, waits or process handles must use an explicit supported contract:
what was admitted, what operation/handle is tracked, how results arrive, how
cancellation is fenced, and how the exact task resumes. A returned handle is not
proof of successful task completion. Monty owns sequencing and state handoff.
Child tasks use supported admission on the same global service with explicit
typed inputs/results and parent claims; do not create a child VM for data handoff.
A native Tool's supported subprocess is an implementation boundary, not a second
orchestrator or permission to share unrelated task state/secrets.

Exactly one global Monty Orchestrator starts at instance boot and remains alive
throughout ordinary task execution. Only instance shutdown or supervised
fatal-runtime recovery may end that VM's lifetime.
A Tool call is bounded work, not another global orchestrator lifecycle. Legacy
`host.run_program` delegation is not the ordinary retained task API.
Finishing/cancelling a Tool invocation or task must not
terminate the instance VM. Rust's infrastructure may supervise admission,
shutdown and technical cleanup; it does not add a second Recipe executor.

**Crash recovery requires durable effect reconciliation.** Follow
[simplified_v3.md](simplified_v3.md)'s Phase 3a shutdown/recovery contract. VM
memory is not a durable checkpoint. Use supported persistence to retain the
run/attempt identity, pinned workflow references, continuation position,
dispatch attempt counts, operation identity, any idempotency key and arguments,
and confirmed or unresolved effect status needed for safe recovery. Record
dispatch intent/count through the durable recovery contract before dispatch;
an interrupted dispatch remains unresolved unless evidence establishes its
outcome. Do not infer that no effect occurred because its completion record is
missing. Keep secrets out of model-visible continuation data.

A VM crash, timeout or reply-database failure must not automatically replay the
entire Recipe or reset its Tool attempt counts. Preserve confirmed effects.
Expose unknown effect status as unresolved and use supported operation-specific
status lookup, durable deduplication or explicit reconciliation before deciding
whether the approved retry contract permits another dispatch. Without such
evidence, do not replay the operation or claim exactly-once external execution.
Reconciliation is recovery work, not a new Tool permission grant; any Tool call
still requires current policy, technical constraints and a fresh valid attempt.

On fatal VM failure, close admission/dispatch and fence the old service/attempt
generation. Only the supervisor may activate a replacement global VM, after
required status reconciliation; never run parallel replacement orchestrators or
silently fall back to Tier 2 or a per-chat VM. Restore only an explicitly
validated continuation with its retained versions and recorded effects. For an
associated ordinary user query, the orchestrator applies the
[acknowledged repair-queue handoff](recipe.md#repair-queue-handoff-for-ordinary-user-queries-operator-override)
before No-Match reclassification. A queue acknowledgement grants neither VM
replacement nor permission to replay confirmed/unresolved effects.

During normal shutdown, stop admission/producers, boundedly drain or address cancellation/
suspension, persist results/status, stop and join the orchestrator, then release
remaining services and stop embedded PostgreSQL last. These are target runtime
requirements; this guide does not implement durable recovery.

## 9. Source-checked examples inspired by the archive

These examples illustrate definitions and expected source behavior, not
activated components, production-path test evidence or guaranteed callable
adapters. Resolve actual UUIDs, compatible registrations, ToolSkills and approved
usage associations before execution. On the retained path `inputs` is supplied
by the invocation; legacy callers must migrate to that supported runner. No archive `source: system` field grants permission.

### A. Read a line interval: one Tool, several reusable usages

The archive's Step 2 defines `builtin.read_file` and file-reading usage stacks.
Its `range` parameter and `{content, line_count, path}` output are historical.
The inspected [current backend](crates/brassclaw_first_party_extensions/src/coding/file.rs)
uses `path`, optional `offset` and optional `limit`, returning:

```json
{
  "content": "     2│ beta\n     3│ gamma",
  "total_lines": 4,
  "lines_shown": 2,
  "truncated_by_default": false,
  "path": "/workspace/notes.txt"
}
```

For an explicitly provisioned permitted text fixture containing
`alpha\nbeta\ngamma\ndelta\n`, arguments `offset=2`, `limit=2` yield that payload
according to source. The backend treats offset as one-based (zero is also
accepted), clamps to EOF, prefixes line numbers, probes for binary content and
rejects files above the live `max_coding_read_bytes` setting (default 10 MiB).
Without an explicit range,
it applies the current default line cap; inspect the selected version's limits.

A separate registered `representation="raw_utf8_preserved"` profile now captures
complete valid UTF-8 without display formatting and forbids range fields. Its
four-field output and immutable capture identity are documented in
[the raw-file contract](docs/reborn/raw-file-snapshot.md), with scoped native
acceptance. Its canonical usage and R10 pure/consumer qualification remain open;
this interval example still describes numbered display output.

The reusable interval Skill in skills.md deliberately restricts
`1 <= start_line <= end_line <= 2147483647` and computes the inclusive length.
Its associated preloadable function definition is:

```python
def read_file_interval(path, start_line, end_line):
    # The invocation boundary validates types and bounds before this call.
    if not (1 <= start_line <= end_line <= 2147483647):
        raise ValueError("Invalid or unrepresentable line interval")
    limit = end_line - start_line + 1
    if not (1 <= limit <= 2147483647):
        raise ValueError("Invalid or unrepresentable interval length")
    return host.read_file(path=path, offset=start_line, limit=limit)
```

Declare its actual positional export, required path/integer contracts and
dependencies before use. The numeric comparison alone does not reject booleans
or fractional values; the typed invocation boundary must reject them first.
Load the definition without effects. After its matching ToolSkill binding, the
runner's conceptual invocation is:

```python
result = read_file_interval(
    path=inputs["path"], start_line=inputs["start_line"], end_line=inputs["end_line"]
)
```

This invocation is not another preload component body or a reason to resolve the
export again by name. The runner calls the exact previously selected export;
its validated return value becomes the step result.

The Tool remains the file-reading primitive. The Skill/code implement one
bounded interval usage. A Recipe supplies the path/numbers, binds the ToolSkill,
invokes the pinned exported function and uses its result in separate later steps. Another usage
may read a file head using the same Tool; neither needs a new Rust primitive.
Confirm the host adapter really accepts these keywords and that the selected
Monty runtime supports the guards before activation.

### B. JSON operations: operation selection does not create a workflow Tool

Archive Step 15 describes `builtin.json`. Its current
[Rust handler](crates/brassclaw_host_runtime/src/first_party_tools/json.rs)
implements `parse`, `stringify`, `query` and `validate` behind an explicit selector.
For example, the `parse` branch accepts a string under `data` and returns the
parsed JSON value; malformed input fails. A conceptual single-call usage is:

```python
# Illustrative mapping export; declare its contracts/dependencies before use.
# A compatible registered host.json adapter must exist.
def parse_json_text(inputs):
    return host.json(operation="parse", data=inputs["json_text"])
```

Input `{"name":"Ada"}` as one string produces the corresponding object. It
remains data, never Python source. Loading this definition makes no Tool call;
the Recipe invokes its selected export with typed inputs. A Recipe that also
queries, transforms or posts the object expresses those usages as separate reusable steps, subject to
the documented dependent-chain exception; it does not require a new Rust
parse-and-answer Tool.

The current handler also supports the separately bounded `sha256_utf8` batch
operation; its exact input/output limits belong to that existing operation
contract. Do not infer shared semantics from the generic JSON Tool name.

The archive says a missing query path returns null. The inspected current
`query_json` instead returns an input error on a missing field/index. The current
`validate` branch checks JSON syntax, returning `{"valid": boolean}`; it does
not validate an arbitrary recursive Skill schema. Resource/transport failures
can still fail the operation instead of returning `valid:false`. The current
parser uses last-key-wins behavior for duplicate object keys; do not use that
behavior to certify trusted review/approval metadata whose contract rejects
duplicates. Use its required strict reader. Syntax validity is not program-logic
correctness, trusted provenance or component approval.

### C. Shell and process work: approval does not change the tier

Archive Step 1 describes `builtin.shell` as the sandboxed process primitive.
**Every Recipe using `builtin.shell` is Tier 1**, including fixed commands such
as `cargo build`. `builtin.spawn_subagent` Recipes are also always Tier 1.
Historical `shell-safe-fixed` Tier-0 examples do not apply to final v3.

A shell Tool provides permitted process execution, not a replacement agent loop.
The Recipe supplies explicit work, validates required inputs, uses a compatible
ToolSkill/PythonCode usage and interprets the result according to the actual
process/output contract. Global allow/block, sandbox, network/secret limits and
cancellation still apply. A compiler exit code alone does not establish Tool
approval, loading, behavioral correctness or availability in `host.*`.

### D. Legacy compose/run operations and the retained production path

`host.compose_orchestrator` and `host.run_program` have Rust handlers in the
[legacy orchestrator bridge](crates/brassclaw_engine/src/executor/orchestrator.rs).
They are infrastructure Tools/host operations; they do not compile a new Rust
program merely because a Recipe is composed.

- Composition asks IBS/composition to assemble the selected Recipe's executable
  structure, component context and binding directives. It is not proof that
  the resulting Python logic achieves the user's goal.
- Program execution delegates supplied Python to the supported Monty path.
  Parsing catches syntax errors; runtime checks catch supported execution/type
  errors. Neither proves general business logic correct. Applicable own A
  Q1/Q2 or exact S qualification and behavioral acceptance precede activation.
- The inspected `handle_run_program` accepts an explicit object `recipe_state`
  as its second positional argument and delegates it as data. This is evidence
  of a state-handoff path, not proof of the complete target `inputs` interface,
  recursive schema validation or global-Monty production cutover.
- That legacy composer substitutes values into source and does not establish
  immutable manifest/binding preparation. Ordinary global tasks instead use
  retained instructions, recursive typed inputs, pinned preload exports and
  exact Tool/association selections. Migrate remaining legacy consumers to
  that existing path; do not recreate the retained runner or execute raw input
  through compose/run as a substitute.

Do not infer a universal keyword schema from seed prose. The reply adapter now
accepts the canonical `host.post_reply(answer=<string>)` contract. It retains
`text=<string>` and one positional string for already-selected legacy code.
Exactly one argument is permitted: missing, duplicate/conflicting, unknown,
non-string or empty replies fail before transcript/event mutation. Values are
not coerced into reply text. The legacy engine adapter still returns null after
an in-memory append; that is not the global task host's durable `msg:` reply
reference contract. Global production wiring must use the admitted task's
transcript port and resolve its actual finalized reference.

## 10. When and how to create a new Tool

1. Start with the Recipe goal. Search existing Tools, ToolSkills, Skills and
   PythonCode. If existing primitives can achieve it with more steps, author or
   reuse those components. Do not write a specialized Rust workflow Tool.
2. Identify the genuinely missing system-level primitive. Complete section 6's
   contract, including why no existing Tool provides it. A different parameter
   combination, workflow order, format or user phrase normally needs a usage or
   Recipe variant, not a new primitive.
3. Implement that primitive through the actual supported Rust host/extension
   contract. Preserve kernel boundaries; inspect signatures, effects, inputs,
   output/error adapters, ABI and technical services before coding.
4. Compile and verify the implementation under the development policy. A Tier-1
   Recipe may author Rust and call an existing approved build/compiler or shell
   Tool. Generated source is an intentional artifact to review; normal arguments
   still travel as data. Creating a ToolSkill descriptor needs no Rust compilation.
5. Prepare the Tool definition and compatible ToolSkill, small PythonCode and
   complete Skill usage; define a verification Recipe with meaningful inputs,
   effects and failure cases. Reuse existing components where contracts fit.
6. Qualify the Tool itself first against trusted existing native test boundaries,
   then its ToolSkill, then the Skill/implementation function. The future usage
   Skill is not a prerequisite for the Tool's own approval; draft testing is bounded
   and grants no ordinary activation. Use the applicable approval owner. Installed-instance authored versions need
   trusted Q1/behavior/human Q2; shipped first-party components use controlled
   system-seed bootstrap with exact integrity/Q1/behavior evidence and no extra
   human Q2 action on the installed instance. Labels do not establish provenance.
   Verify real host/kernel/runner behavior and own A approval or exact S usage evidence;
   distinguish expected results from observed acceptance.
7. Register/load the validated implementation for ordinary production use and activate the compatible
   approved component set coherently through supported lifecycle paths. Required
   validation occurs before normal task exposure; never use an ordinary matched
   task as an unapproved test runner. Do not invent a functioning loader/API.
8. Following tasks may select the new active versions. An already running task
   does not silently acquire a freshly created Tool; use a subsequent task or
   an explicitly specified, validated continuation/version-selection contract.
9. Report UUIDs/revisions/artifact identities, registration, approval evidence,
   actual callable signatures, test evidence and missing support. A compiled
   binary or Markdown row is not an activated callable.

Trusted validation can exercise draft artifacts in its explicit constrained
validation environment. That does not expose drafts to ordinary matched tasks
or bypass the kernel. A new Tool needs a missing primitive. Required runtime,
persistence, binding, lifecycle or kernel repairs may also need Rust in their
owning layer; they do not justify hiding user workflow sequencing in a Tool.
Most capability additions remain component-library work.

## 11. Storage and implementation status today

The [current Tool store](crates/brassclaw_reborn_composition/src/pg_tool_store.rs)
provides `NewPgTool` with existing storage identity fields, name, description,
parameter schema/template, effect type, preconditions, error-handling metadata,
consumer tags, source, validation status and `capability_id`. Class 0 and other
fields are supplied by current database defaults. It does not implement this
guide's complete immutable artifact/approval/snapshot contract.

Its insert path is scoped and uses `ON CONFLICT DO NOTHING`; an existing row is
not replaced by inserting new text under the same name. Its current
`source: system` insert behavior is not an authoring mechanism for bypassing Q2.
Use supported APIs only; do not add invented version/artifact fields to that
constructor or mutate approved rows to simulate immutable version activation.

The current [ToolRegistry](crates/brassclaw_capabilities/src/tool_registry.rs)
is a validation snapshot of names, not a loader, executable implementation,
complete runtime registry or live permission source. Its scoped storage behavior
is existing implementation, not final v3's operator role model.

The [instance policy authorizer](crates/brassclaw_authorization/src/instance_policy.rs)
and [prepared-dispatch admission](crates/brassclaw_capabilities/src/host.rs)
provide initial live-policy infrastructure. Legacy grants/approval paths still
exist. These pieces do not certify a complete production cutover for every
host operation. Verify the selected production caller before making that claim.

The global Monty service, typed retained inputs/recursive bindings, immutable
component revisions and exact association approval paths are implemented for
selected qualified graphs. Native identity/integrity and current Tool policy are
checked at actual dispatch. Full-library migration, cross-upgrade native artifact
loading and durable recovery remain open; reuse the existing owners in the
status index instead of recreating them.

## 12. Acceptance and authoring checklist

Use real implementations and relevant production paths where supported. This
matrix specifies required outcomes; it is not a record of passing tests.
Apply relevant cases at the appropriate integration/activation milestone and
reuse valid evidence rather than rerunning the entire matrix after each edit.
A prerequisite or constrained draft check can be complete without establishing
public activation, full-plan acceptance or durable recovery. Skipped or zero
selected required tests establish no passing behavior.

| Case | Required outcome |
| --- | --- |
| Existing primitive solves the task | Reuse components/Recipe; no unnecessary Rust Tool |
| Valid binding with no execution step | Binding causes no operation; missing matching executable usage is rejected |
| Allowed valid invocation | Correct selected handler executes once; actual payload matches its contract |
| Invalid nested/type/numeric input | Rejected before the declared effect; no implicit conversion or source substitution |
| Tool blocked after binding or wait | Next dispatch refused despite retained approved code; no new effect |
| Tool dispatch ID/alias changes between retained versions | Current block applies to every version/alias of the same Tool; missing/conflicting identity mapping refuses dispatch |
| Policy unavailable/invalid | Fail closed; previous allow setting is not silently reused |
| New implementation activated during pause | Old task resumes old artifact/contracts; new task selects coherent new versions |
| Metadata/artifact or association approval mismatch | Assembly fails before effects; no newest-handler substitution or approval inference |
| Timeout after possible external effect | Preserve any trusted known outcome; otherwise classify unresolved completion, with no unsafe replay |
| VM crash after possible external effect | Durable counts and confirmed/unresolved effects retained; no whole-Recipe replay; continuation/retry only after safe reconciliation |
| Fatal VM recovery or shutdown | Old generation fenced; supervised replacement only after required reconciliation; no parallel VM or silent fallback; orderly persistence and shutdown |
| Completed effect followed by bad output/reply | Dependent execution fails; completed Tool call is not repeated |
| Supported safe retry | Explicit eligible outcome and verified read-only or durable deduplication evidence; preserve logical invocation/count and deduplication key/arguments where required; recheck policy/freshness |
| Stale/cancelled attempt | No new dispatch/reply; task state/results remain correctly fenced |
| Draft or merely compiled Tool | No ordinary task exposure until required validation/activation/registration |
| Shell or spawn_subagent usage | Tier 1 even when fixed, seeded or approved |
| Pure logic or deterministic input checks | No artificial Tool or LLM call; Tier 0 remains possible |
| Task completion/cancellation | Global Monty stays alive; release transient resources without deleting required continuations, native custody or unresolved-effect evidence |

- [ ] One primitive purpose and its operations/effects are explicit.
- [ ] Existing Tools and usage components were searched before writing Rust.
- [ ] Stable Tool UUID, capability ID, host callable and implementation identity are mapped.
- [ ] Every retained dispatch ID/alias resolves to the same Tool's current global policy; invalid mappings fail closed.
- [ ] Registered schemas, actual Rust parameters and host adapters agree.
- [ ] Recursive usage contracts and transport/computed numeric bounds are explicit.
- [ ] Result payload, wrapper, error classification and completion certainty are distinguished.
- [ ] ToolSkill binding executes nothing and grants no permission.
- [ ] Recipe step grain, internal composition and dependent-chain limits are observed.
- [ ] Exact Q1/behavior plus authored human Q2 or verified system-seed bootstrap
  integrity/provenance evidence exists before coherent activation.
- [ ] Own A Tool approval and needed compatibility hold; S usage evidence does not substitute for prerequisite Tool/ToolSkill approval.
- [ ] Workflow snapshots retain actual immutable Tool artifacts across waits/child execution/resume.
- [ ] Current global policy and technical constraints apply before every dispatch/retry.
- [ ] No legacy role checks or invocation approval leases are added as final v3 requirements.
- [ ] Persistent retry counts, eligible outcomes, read-only or durable
  deduplication evidence and unknown-completion handling are explicit.
- [ ] Durable crash reconciliation preserves counts, selected versions and effect status; supervised recovery never blindly replays a Recipe.
- [ ] Behavioral evidence covers success, denial, failure, cancellation and update races as relevant.
- [ ] Registration/loading and actual runner support are verified, not inferred from compilation.
- [ ] Archive differences and missing implementation support are reported honestly.

Read `LOCAL_TEST_ENV.md` if present before remote tests/provider setup. Follow
the development policy for meaningful checks and evidence reuse. Ordinary prose
needs diff/link/consistency checks rather than Cargo alone. This guide is also a
packaged reference: changed embedded content follows the applicable seed/integrity
contract before a new runtime package is accepted. Implementing a Tool or claiming
runtime enforcement requires actual schema, approval, integrity and behavioral
evidence for that scope; editing this guide does not supply it.

## References

- [Recipe authoring and actual IBS schema](recipe.md)
- [Skill contracts, association approval, schemas and retry rules](skills.md)
- [Final simplified-v3 architecture and authorization](simplified_v3.md)
- [Historical built-in component stacks](docs/archive/builtin_stuff_v3.md)
- [Tools subsystem and legacy/current implementation notes](docs/agents-v3/06-tools-system.md)
- [Current Tool store](crates/brassclaw_reborn_composition/src/pg_tool_store.rs)
- [Current validation name registry](crates/brassclaw_capabilities/src/tool_registry.rs)
- [Capability descriptors and effect kinds](crates/brassclaw_host_api/src/capability.rs)
- [Live instance policy infrastructure](crates/brassclaw_authorization/src/instance_policy.rs)
- [Capability dispatch and prepared admission](crates/brassclaw_capabilities/src/host.rs)
- [Current file-read implementation](crates/brassclaw_first_party_extensions/src/coding/file.rs)
- [Current file numeric decoding](crates/brassclaw_first_party_extensions/src/coding/inputs.rs)
- [Current file technical limits](crates/brassclaw_first_party_extensions/src/coding/config.rs)
- [Current JSON implementation](crates/brassclaw_host_runtime/src/first_party_tools/json.rs)
- [Current Rust orchestrator host bridge](crates/brassclaw_engine/src/executor/orchestrator.rs)
- [Current Python composer](crates/brassclaw_engine/src/memory/composition.rs)
- [Current IBS types and builder](crates/brassclaw_engine/src/memory/instruction_builder.rs)
