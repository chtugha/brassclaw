# ToolSkill definition and authoring instructions — final v3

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


This guide explains what a ToolSkill is, when to reuse one and how to author a
new one. MUST means required. A binding with unresolved identity, parameter,
implementation or approval requirements is incomplete.

Read [recipe.md](recipe.md), [skills.md](skills.md) and [tools.md](tools.md)
before creating components. Recipe and Skill authoring follow those ground-truth
guides. [simplified_v3.md](simplified_v3.md) defines the binding runtime and
authorization target; [the development policy](docs/development-policy.md)
defines relevant verification. Historical examples and source comments do not
override these contracts.

For development, follow the policy's bounded work packages: inspect the affected
contracts/callers, complete connected changes, review the relevant diff, then run
the smallest sufficient validation batch. Reuse current source knowledge and
applicable passing evidence. A concrete uncertainty can justify an early check;
an edit alone does not justify rebuilding or rerunning the entire acceptance
matrix. Draft validation, component approval and ordinary activation remain
distinct; a draft need not already be activated to be reviewed.

**Status:** final-v3 requirements coexist with historical legacy-store observations.
The ordinary retained path already supports immutable revisions, structured
bindings and exact associations for selected qualified graphs. The status index
owns current coverage and remaining gaps. Do not infer missing infrastructure
from an old constructor, or treat a design record as an accepted insert request.

## 1. The definition

A **ToolSkill is a reusable Rust-side binding descriptor for a compatible area of one Tool**.
It tells IBS/composition which existing Rust Tool must be made available and
what binding contract applies: identity, supported callable, parameters,
prerequisites, result/error expectations and compatibility requirements.
It is component **class 13**, stored today in `reborn_tool_skills`.

A ToolSkill prepares availability. **It executes nothing and grants no
permission.** Actual execution happens when the Orchestrator runs approved
PythonCode that calls `host.<tool>(...)`. The kernel checks the current global
Tool policy and technical constraints before that call is dispatched.

**The Orchestrator needs the Skill to know how to use the Tool.** Its prose
explains the purpose, exact arguments, prerequisites and result/error handling;
its explicitly associated PythonCode defines the exported functions implementing that usage. A ToolSkill
does not replace either part. IBS/composition must identify the approved Skill,
its executable component and their compatible ToolSkill/Tool association when
preparing the usage. In Tier 0, Monty invokes the pinned preloaded export without
an LLM interpreting the prose. Explicit Tier-1 LLM work can use the Skill prose
as instructions/context. Deterministic execution does not make the Skill
prose-only, optional to the usage association or executable Python itself.

Think of these as separate objects:

- The **Tool** is the Rust machine that performs an operation.
- The **ToolSkill** is its binding specification for IBS.
- The **Skill** explains one usage and includes explicitly associated executable
  PythonCode implementing that usage.
- The **PythonCode** is what Monty runs to call the machine or perform pure logic.
- The **Recipe** orders these usages and connects their inputs and results.

Do not write a ToolSkill as a task plan. It must not decide the user's goal,
run a workflow, interpret a prompt, invoke an LLM or call another Tool. Such
behavior belongs in Recipe steps and their executable components.

## 2. ToolSkill, Tool, Skill and PythonCode are different

| Component | Class | Consumer and responsibility | Does not do |
| --- | --- | --- | --- |
| Tool | 0 | Rust host/kernel boundary; performs a declared primitive operation | Choose the Recipe workflow |
| ToolSkill | 13 | IBS/Rust-side preparation; describes one Tool binding | Execute Python/Rust or authorize dispatch |
| Skill | 1–3 | One usage: prose plus an explicitly associated preloadable function interface; prose can inform explicit Tier-1 LLM work | Replace a ToolSkill or hide a multi-Tool task |
| PythonCode | 22 | Monty; executable usage or pure-logic building block | Register a handler merely by naming it |
| Recipe | 21 | IBS/composition and Orchestrator; selects, orders and connects components | Implement a new Rust primitive merely by describing it |
| ExtensionCatalogue | 23 | Domain overview and Recipe inventory | Replace individual binding or usage contracts |

The final-v3 goal is a small reusable primitive surface, many ToolSkills, many
Skills, very many small PythonCode components and Recipes assembling them into
useful tasks. Prefer clear reusable steps over specialized Rust workflow Tools.

**Rust-side means responsibility, not source language.** A ToolSkill is metadata;
it is not a Rust function and normally needs no compilation. Its stored text may
explain the binding to authors or validators, but is not Orchestrator usage prose
and is never an executable entry point. A code-looking example in its `content`
field does not make it PythonCode.

Consumer tags, a row appearing in a prompt, or a composer collecting class 13
into a field named `skills` do not change the component's definition. A Skill
still needs both its prose and associated executable class-22 component.

## 3. Reuse or create: decide before writing

Start with the task's Recipe or the reusable Skill usage you want to support.
Inspect the relevant supported catalogue, seed owners and actual consumers.
Use the [historical inventory](docs/archive/builtin_stuff_v3.md) as supplementary
context, not proof of current signatures or support. Reuse already established
source knowledge while it remains current; do not repeat a whole-library search
for each local edit. A matching name alone is insufficient.

| Situation | Correct action |
| --- | --- |
| Existing binding supports the same Tool, callable and argument contract | Reuse its stable ToolSkill UUID |
| Only the user's phrasing or capture layout changes | Change the Recipe variant/intents; reuse binding and usage where compatible |
| Different usage of the same compatible binding | Create/reuse the Skill and PythonCode; a new ToolSkill is not automatic |
| A different operation selector or binding contract is needed | Reuse the same descriptor if it covers that operation; split only a meaningfully different binding area |
| Existing ToolSkill is wrong or its contract changes | Review its own immutable A successor and compatibility; S additionally qualifies required exact usages |
| Several Tools are needed to reach the goal | Create separate Recipe usages/steps; do not bundle them in a ToolSkill |
| No existing Tool supplies a genuinely necessary primitive | Follow tools.md to implement the Tool, then prepare compatible components |

One Tool can have several ToolSkills. For example, a JSON primitive can expose
`query`, `stringify` and `validate` operations with different binding contracts.
These are not three new Rust workflow Tools. Several Skills can also reuse one
ToolSkill when their single-usage contracts remain compatible.

A new ToolSkill may be drafted independently of a larger product Recipe.
Qualify its associated usage through supported contained review or a consuming/test
workflow; no dedicated per-Skill or MCP Recipe is required. An unused metadata row
alone is not evidence of a working binding. MCP command qualification applies only
to intended publications.

## 4. What happens when a Recipe uses a ToolSkill

Use [the cross-guide ownership table](recipe.md#ownership-across-the-four-guides)
for authoritative record placement and
[the dependency directions](recipe.md#dependency-edges-and-canonical-recipe-links)
to avoid turning compatible-usage inventories into dependency cycles.

The normal single-Tool sequence is:

```text
Matched Recipe/variant and typed inputs
  -> IBS/composition selects one consistent approved catalogue snapshot
  -> selects and pins exact component versions and association approval
  -> identifies the Skill's usage instructions and associated PythonCode
     (prose supplies explicit Tier-1 context; code implements the approved usage)
  -> Rust-channel step references one class-13 ToolSkill UUID
  -> supported binding preparation makes its selected host callable available
     (no Tool execution, no permission grant)
  -> immediately following Orchestrator-channel step references one class-22 UUID
  -> selected definitions preload without effects; Monty invokes the pinned export
     with its typed step-local arguments
  -> PythonCode calls host.<tool>(...)
  -> kernel checks live policy, technical constraints and execution freshness
  -> selected Rust implementation executes and returns its actual outcome
  -> Monty validates/retains results and continues the Recipe
```

Follow [recipe.md's persisted IBS schema](recipe.md#7-emit-the-actual-persisted-ibs-schema):
use `knowledge`, `stepnumber`, `type` and `include`, not invented `channel` or
`step_id` fields in stored Recipe JSON. `channel` is useful explanatory language;
the current stored step uses `knowledge`.

Each `type: "component"` step references exactly **one stable component UUID**.
The Rust step references the ToolSkill; the following Orchestrator step references
the associated PythonCode. Do not add the Tool, Skill prose or a second ToolSkill
to the same `include` array. The explicit association/dependency contract supplies
required supporting identities; merely adding labels to `goal` or `content`
does not supply a machine association.

Pure-logic PythonCode needs no artificial ToolSkill or Rust binding step. A
Tool-calling component normally makes one call. Internal PythonCode composition
is permitted, but independent Tool dispatches still require separate execution
steps. The direct dependent-chain exception in recipe.md remains applicable:
document and verify coverage of every Tool binding in the chain. A single-Tool
descriptor cannot cover a second Tool. Do not invent multi-component steps or
claim chain support without a verified binding path; separate reusable paired
steps are required on the current ordinary retained runner, which admits one
binding and one actual Tool call per executable step. The historical exception
does not enable a second call on that runner.

## 5. Complete the binding design before creating a row

Fill out the following **authoring record**. It is a review template, not a new
JSON format or an insert request. Put structured identities/contracts into the
supported store/association mechanism when implemented. Do not pretend prose
fields give IBS deterministic guarantees.

```text
ToolSkill stable UUID (existing or allocated through supported creation):
Name and one-sentence binding purpose:
Tool stable UUID and actual registered capability ID:
Exact host callable and supported adapter/ABI:
One operation/selector, if applicable:
Required arguments and their types:
Optional arguments and explicit missing/default/null behavior:
Fixed arguments or restrictions for this binding:
Recursive schemas and transport/Tool numeric bounds:
How Skill local inputs or approved computed arguments supply Tool parameters:
Prerequisites, external authentication and technical constraints:
Actual success payload and any outer wrapper:
Actual error/completion signals and their classification:
Effect type and supported cancellation/wait behavior:
Compatible Skill/PythonCode UUIDs and explicit associations:
Allowed failure/retry contract and trusted safety evidence:
Referenced metadata dependencies, if any:
Consuming Recipe tier restrictions:
Required own binding validation; applicable A function or exact S usage evidence:
Verification workflow and concrete expected outcomes:
Actual registration/binding/runner support and unresolved gaps:
```

Each item needs a concrete answer, a reference to the exact existing contract,
or a justified “not applicable.” Record unresolved items as gaps; do not invent
values to make the draft appear complete. Do not write “whatever parameters
are needed,” “use the appropriate Tool,” “retry on
failure,” “the agent decides,” or “returns useful data.”

### Identity and binding rules

1. Resolve the Tool UUID to class 0 and the ToolSkill UUID to class 13.
   Resolve associated PythonCode to class 22 and Skill to classes 1–3.
   Names are labels, not identity or approval evidence.
2. Verify the capability ID, callable and adapter against actual registration.
   Do not derive `host.read_file` just by stripping `builtin.` from an ID.
3. Confirm the selected immutable implementation is available and compatible.
   A Tool row, successful build or nonempty artifact path proves neither loading
   nor callable availability.
4. Follow tools.md's stable Tool policy identity rule. All retained dispatch
   IDs/aliases of that Tool must receive its current global decision. Missing,
   ambiguous or conflicting identity mappings fail closed.
5. Do not store a permission grant, old policy decision, secret, claim token or
   per-task credential in reusable ToolSkill metadata. External authentication
   uses the supported protected host boundary.

### Parameter and result rules

1. Read the actual Rust signature, registered schema and host adapter. List
   exact keywords, types and omitted-argument behavior. Check all three agree.
2. Distinguish **Tool parameters** from **Skill local inputs**. A Skill can take
   `start_line`/`end_line` and compute `offset`/`limit`; those local names are not
   new parameters accepted by the Rust Tool.
3. A usage may narrow a Tool contract. It must not widen the primitive's accepted
   types, bounds, operations or effects. Fixed selector values must agree with
   approved PythonCode and the actual Tool operation.
4. Use skills.md's recursive usage contracts for nested values, defaults,
   computed arguments and producer/consumer compatibility. No untyped list,
   undefined object fields or unexplained `any` in a supposedly exact contract.
   The Skill's ValueSchema and a Tool's registered parameter schema are distinct
   formats; validate their compatibility, not their textual equality.
5. Missing and null are different. Apply declared consumer defaults only to
   missing inputs; never replace invalid/null values or invent output fields.
   An omitted optional Tool parameter is also different from sending null.
   State whether code omits it, supplies a valid default or intentionally sends
   an allowed null. Do not assume the adapter performs this conversion.
6. Declare numeric bounds that survive capture, transport, Monty arithmetic and
   Tool decoding. Reject booleans as integers and oversized values before the
   dispatch. Validate computed arguments as well as original inputs.
7. Describe the actual Tool payload, error signals and completion meaning.
   Distinguish it from the export's return value and any legacy outer
   `host.run_program` response. A process handle is not completed success; an
   error dictionary is not a successful payload just because it is data.
   Follow [the result ownership contract](skills.md#result-ownership-and-validation-boundaries):
   binding metadata describes the primitive/adapter payload, while the usage
   association and code agree on the export return contract. An explicit code
   transformation may change that shape; metadata does not perform it.

### Template and data rules

Runtime values are **data, never replacement Python source**. The Recipe maps
captures, typed constants and earlier results to local `inputs["name"]` values.
PythonCode supplies the actual Tool arguments. ToolSkill metadata does not parse
the user's whole message or manufacture missing values.

Follow recipe.md's exact reference grammar for Recipe metadata:
`{{vars.name}}`, with `name` matching `[a-z][a-z0-9_]*`, as a whole-value
reference. No embedded expressions, surrounding text or Python evaluation.
The reference identifies data; it is not a string interpolation instruction.
Ordinary input containing these characters remains ordinary data.

Existing ToolSkill seeds also contain `{{path}}` and other legacy templates.
Those are not the target Recipe grammar or proof of typed binding. Do not copy
them into approved Python source. The current ToolSkill `param_template` field
does not establish a universal runtime parser/defaulting API; verify the selected
consumer. Keep reusable argument mapping in skills.md's explicit association,
where `arguments` names local inputs and `code_arguments` describes approved
fixed/computed arguments. Metadata must not independently override code arguments
or introduce a second hidden invocation.

## 6. Write metadata, not an execution body

Use this structure when documenting a binding for review. It can guide a
description/body, but is not an executable format:

```text
Binding purpose
Prepare one named Tool operation for an associated executable usage.

Identity
ToolSkill UUID; Tool UUID; capability ID; exact host callable; adapter contract.

Arguments
Actual Tool parameter names and recursive contracts; fixed selector/restrictions;
optional/default/null rules; compatible usage inputs/computed arguments.

Prerequisites and limits
Required prepared data, external authentication and technical constraints.

Result and errors
Actual success payload and completion signals; errors to surface to Monty.

Compatibility and evidence
Associated usage identities; dependencies; supported approval/binding evidence.
```

Human-readable metadata is allowed. It does not become Skill prose consumed by
an LLM to decide how a Tier-0 call should work. IBS uses approved structured
records and associations; it does not infer arbitrary contracts or approve
meaning by reading free text at task startup.

Put the instructions telling the Orchestrator **how to use the Tool** in the
Skill, following skills.md's prose template, and implement them in its associated
PythonCode. Put the specification telling IBS **how to prepare that Tool's
binding** in the ToolSkill. Both must describe compatible contracts, and both
must be present in the approved usage relationship. Neither a binding alone
nor an unassociated code example is a complete Skill usage.

**Never place these in a ToolSkill:** executable Python, a Rust implementation,
user-message captures, generated answers, a multi-Tool sequence, conditional
workflow decisions, reply posting, automatic retry code or a permission lease.
A quoted call signature may document the adapter, but must not be run as code.

Existing `content` examples beginning “Call host…” are historical stored text.
Their wording is not evidence that a Rust binding step executes that call.
Executable instructions belong in a separately identified class-22 component.

## 7. Current storage: what exists and what does not

The current [ToolSkill store](crates/brassclaw_reborn_composition/src/pg_tool_skill_store.rs)
provides the following `NewPgToolSkill` constructor fields. This is the inspected
internal Rust constructor, not a promised public API or complete v3 schema.

| Field(s) | Current meaning and authoring caution |
| --- | --- |
| `tenant_id`, `user_id`, `agent_id`, `project_id` | Existing scoped storage identity; not final-v3 operator role checks or Tool grants |
| `name` | Human label; current original DDL requires 1–64 lowercase letters/digits/hyphens with alphanumeric ends |
| `description` | Current original DDL requires 1–1024 characters; do not use it as an executable body |
| `content` | Stored ToolSkill text; not executable PythonCode |
| `prior_knowledge_content` | Optional alternate text in retrieval; must not contradict the reviewed binding |
| `override_prompt_creation` | Existing prompt assembly flag; neither permission nor executable association |
| `tool_name` | Optional stored name; not a full UUID/version/adapter identity contract |
| `param_schema` | Optional JSON metadata; current seeds use heterogeneous formats, so a JSON value alone proves no validation |
| `param_template` | Optional parameter/default template metadata; does not guarantee typed transport or template evaluation |
| `consumer_tags` | Existing consumer routing; does not move class 13 to the execution channel |
| `intent_examples` | Optional stored metadata; does not replace Recipe variant routing/layout |
| `source`, `validation_status` | Existing provenance/status fields; labels do not establish trusted Q1/Q2 evidence |
| `includes` | Structural metadata references; existence does not prove recursive expansion or binding preparation |
| `content_checksum` | Optional content digest used by covered system integrity checks; not the complete target contract/artifact manifest |

Class 13, prompt UID, scoring/lifecycle defaults and timestamps are supplied by
database defaults in this constructor. Inspect applied migrations and current
validators before inserting; do not copy obsolete columns from the original
DDL. In particular,
[V070](crates/brassclaw_pg/migrations/V070__reborn_tool_skills_syntax.sql)
drops legacy `queue_code` and `validation_errors` from this table and adds
`includes`. The central validation queue is distinct from this component row.

The constructor has no dedicated `tool_uuid`, callable, result schema,
`preconditions`, `error_handling`, exact-combination approval or complete version
manifest fields. The archive prints some of these as conceptual metadata; that
does not make them accepted constructor arguments. Recording a missing contract
in prose is useful for review, but machine enforcement still requires supported
structured storage and consumers. Do not invent insert fields or a live
`toolskill-binding/1` API to hide that gap.

The insert path uses scope/name uniqueness and `ON CONFLICT DO NOTHING`.
An existing row is left untouched; this is not immutable revision creation.
`Ok(None)` means no row was inserted, not that the proposed new contract was
stored or approved. Resolve and verify the existing selection before reusing it.
The current insert stores the caller's `validation_status` unchanged; a
`source: system` label does not promote pending metadata. Neither a supplied
`validated` string nor a successful insert establishes v3 approval. Installed-
instance authored changes use the supported immutable submission/deployment
path and Q1/behavior/human Q2. Shipped first-party successors use controlled
system-seed integrity/Q1/behavior qualification; the legacy insert is not a bypass.

### Structural metadata includes

V070 describes `includes` as the machine references for structural
`{{component_name}}` description placeholders. This is different from a Recipe
step's `include` list and from PythonCode's internal executable composition.
It does not make a ToolSkill executable or authorize several Tools.

Prefer a self-contained leaf descriptor. Where a supported path composes
binding metadata, require explicit dependency identities, deterministic expansion,
no cycles/missing references/conflicting contracts, and complete version pinning.
The resulting descriptor must still concern one Tool binding. Do not assume
the current engine composer recursively expands these descriptions; verify the
actual consumer or record missing implementation.

### Legacy composition and implemented retained bindings

The [IBS types](crates/brassclaw_engine/src/types/ibs.rs) define `ToolBinding`
separately from a stored ToolSkill. It has `tool_id`, `tool_name`, `params` and
`error_policy`. These are not the ToolSkill constructor's fields. Old comments
mention retired `__execute_action__`; final v3 calls `host.<tool>(...)` from
PythonCode. Do not revive the retired execution path.

The [composer](crates/brassclaw_engine/src/memory/composition.rs) selects class-22
executable bodies from Orchestrator steps and can collect class-13 rows into
its `skills` array if they are included there. Final authoring keeps ToolSkill
UUIDs on the Rust channel; do not use this legacy collection behavior to execute
binding text or insert multi-component steps.

Legacy `rust_directives` are derived from explicit Rust-step `tool_bindings`,
not automatically from every class-13 include. Existing seed helpers can leave
`tool_bindings` empty. A ToolSkill reference or returned directive therefore
does not by itself prove registration, dynamic loading or binding occurred.
Trace the [host compose/run bridge](crates/brassclaw_engine/src/executor/orchestrator.rs)
and the selected runtime before claiming the callable is ready.

The legacy composer performs source substitution and cannot establish these
retained contracts. The ordinary path now reads `tool-skill-binding/1` metadata
from immutable revision documents and prepares exact Tool/Skill/code associations
through `retained_tools` and `retained_reviews`. These are supported structured
revision documents, not extra fields on `NewPgToolSkill`. A descriptor remains
non-executable and grants no permission. Migrate remaining legacy rows/callers
through the existing qualification/activation owners; do not execute metadata or
group independent effects to conceal missing support.

## 8. Versions, approval and live policy

Recipes and reusable associations reference stable UUIDs without version numbers.
At task start **IBS/composition reads the versions**: newest activated, approved
versions from one consistent catalogue snapshot shared with intent matching.
It pins Recipe/variant/`step_link`/step order/input layout, ToolSkill, Tool,
Skill, PythonCode and all dependencies, exact revisions/checksums and exact
association approval references in the ephemeral BuildInstruction. Retain that
selection through the supported task snapshot/continuation contract.

If the selected newest activated, approved versions have incompatible contracts
or lack required own A approval/compatibility or exact S/legacy evidence, assembly fails explicitly
before effects. Do not silently select an older ToolSkill, Tool, Skill,
PythonCode or dependency version to make the combination fit. The existence
of an older approved combination is not permission to downgrade a new task.
This failure is not itself No-Match and must not directly enter Tier 2. An
associated ordinary query may be reclassified only after the
[acknowledged repair-queue handoff](recipe.md#repair-queue-handoff-for-ordinary-user-queries-operator-override),
with its original selection and effect custody preserved. Running tasks retaining
their original pinned selection are not downgrades; they continue that selection.

Execution, child steps, waits, retries and resumption retain the selected
ToolSkill and actual Tool artifact. Never read “latest” midway or rematch the
Recipe on resume. Replacement creates a new immutable version; it does not
overwrite, delete or invalidate the original or require its approval to be
repeated. Keep old artifacts, metadata and evidence while tasks need them.

Authored new versions pass trusted Q1, behavioral evidence and human Q2 before
activation. Author review, relevant automated audits and behavioral validation establish that
binding metadata, Skill prose and PythonCode agree. IBS startup verifies approved
structured contracts/associations; it does not interpret prose or call an LLM
to approve a Tier-0 task.

Use skills.md's unchanged `skill-association/1` technical relationship. In the
successor A path the changed ToolSkill is reviewed against its already valid Tool;
Skill/code jointly validate their own use. There is no extra A association approval
or transitive reapproval of unchanged consumers. Binding successors preserve
still-needed callable/adapter/parameter/result/effect guarantees. Same JSON types
alone do not prove semantics or backward compatibility. The existing catalogue
owner publishes compatible replacements coherently; historical task pins remain.

S retains `skill-association-approval/1` for the exact tested Skill usage after
independent Tool then ToolSkill qualification. Its component list is the selection
closure, not blanket own approval of each dependency. Genuine S uses controlled
integrity/Q1/behavior with null Q2; no additional installed human action. A edits
of seeded rows require own authored Q1/behavior/human Q2. Mixed graphs retain the
actual provenance of each revision. Labels and mutable status fields cannot
choose a mode or transfer an exact S record to changed partner bytes.

See [the functional review and migration contract](skills.md#own-functional-approval-and-successor-compatibility).
Existing authored exact records/readers remain their actual current profile until
its connected successor cutover; no new JSON/API support is implied here.

Approval and version pinning are **not Tool permission**. Before every dispatch,
including retry and dispatch after a wait, the kernel checks the Tool's current
instance-wide allow/block policy, supported technical settings and fresh execution
identity. No additional user/tenant/project/feature-role Tool checks or invocation
approval leases are final-v3 requirements. External authentication, sandbox,
network/secret enforcement, resource limits and cancellation remain effective.

## 9. Errors, retries and tier restrictions

A ToolSkill identifies errors the binding can surface. It does not independently
retry, ignore failures, execute fallback steps or post an answer. The associated
usage's approved failure contract and the Recipe/Orchestrator own recovery.
Conflicting Tool, binding and usage contracts must be resolved before activation.

Follow skills.md's exact failure contract, rather than inventing another retry
format here. `max_attempts` is a positive integer including the initial dispatch;
counts survive waits and worker reclaim. Retry requires explicit eligible outcomes and trusted evidence
for read-only behavior or durable deduplication of the exact usage. Preserve
required arguments and, for deduplicated recovery, the original durable key.
Recheck current policy, cancellation and attempt freshness before each retry.
Unknown completion must be explicitly eligible and covered by its safety evidence;
otherwise stop or use a separate supported reconciliation step.
The current ordinary retained runner requires `stop`/`max_attempts: 1`; the
broader failure declaration does not supply the missing durable retry adapter.
Follow [skills.md's exact support boundary](skills.md#exact-failure-and-retry-contract),
rather than introducing retries in binding metadata, code loops or child tasks.

Current `ToolBinding.error_policy` has legacy `fail`, `ignore`, `retry` and
`fallback` variants. These labels alone do not implement the final failure
contract or prove safe retries. Do not map `ignore` to fabricated success,
blindly retry unknown completion, or treat a fallback step as Tier-2 execution.
Only an actual No-Match initially enters Tier 2; missing bindings, matching
errors and begun Recipe failures remain distinct original failures. The global
orchestrator applies the acknowledged repair-queue handoff above before any
associated ordinary query is reclassified; a binding/error-policy label is no ACK.

A timeout or missing completion record does not prove no effect happened.
Never replay a completed Tool call because output validation, a later step or
reply persistence failed. Follow tools.md for durable dispatch/effect records,
crash reconciliation, stale-attempt fencing and supervised global-VM recovery.
Bindings neither reset attempt counts nor create another Orchestrator lifecycle.

The ToolSkill class does not determine a Recipe tier. Deterministic validation,
computation and result handoff may remain Tier 0. Explicit LLM reasoning or
creative content composition is Tier 1; deterministic storage of supplied,
validated content alone does not require an LLM. **Every shell and spawn_subagent
Recipe is Tier 1**, even with fixed inputs, preseeded components or prior approval. A ToolSkill
named “safe” or marked `validated` cannot change that restriction.

## 10. Worked example: bind file reading, execute an interval usage

This is a design example checked against source, not insertable component data,
an activated binding or observed execution evidence. Resolve real stable UUIDs,
adapter signatures and exact approved versions before use.

### A. Check the primitive before reusing the descriptor

The archive and the current `ts-read-file` seed describe a `range` argument and
`{content, line_count, path}` result. The inspected
[file-read backend](crates/brassclaw_first_party_extensions/src/coding/file.rs)
instead takes `path`, optional `offset` and optional `limit`, and returns
`content`, `total_lines`, `lines_shown`, `truncated_by_default` and `path`.
An adapter could translate contracts, but its existence must be verified.
Do not call an unsupported `range` keyword or silently treat these schemas as
compatible merely because both descriptors say “read file.”

The registered reader also has the distinct complete UTF-8 profile described in
[the raw-file contract](docs/reborn/raw-file-snapshot.md). Its fixed representation,
range rejection and four-field result need a matching qualified usage association;
this preview descriptor is not silently compatible. Native support exists, while
canonical raw usage/R10 approval and consumer migration remain open.

### B. Specify the correct binding

```text
Binding purpose: prepare one file-read Tool call.
Tool: resolved class-0 UUID, registered capability and retained implementation.
Callable: host.read_file, only if the actual adapter supports the following keywords.
ToolSkill: reuse a compatible class-13 UUID or author an approved corrected version.
Arguments: path string; optional offset and limit in the supported Tool representation.
Interval usage: offset and limit are supplied explicitly, each within 1..2147483647.
Prerequisites: permitted path, supported text file, external/host access constraints.
Result: actual payload fields above; errors remain errors, not empty successful reads.
Associated usage: the bounded inclusive-interval Skill and class-22 component.
Recovery for this example: stop on error; no automatic retry or reply in the binding.
```

The primitive treats offset as one-based, also accepts zero, clamps to EOF and
applies its configured default line cap when applicable. The interval usage
deliberately narrows to positive bounded values. This profile is not a universal
Monty maximum or a declaration that the primitive accepts no larger integers.
Verify supported integer transport and actual technical limits in the selected
implementation; [skills.md](skills.md) specifies the full interval contracts.

### C. Keep the execution in PythonCode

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

Declare the export and exact path/integer contracts before use. Comparisons alone
do not reject booleans or fractional values; the typed boundary must reject them.
Load the definition without effects. After the matching ToolSkill binding, the
runner's conceptual invocation is:

```python
result = read_file_interval(
    path=inputs["path"], start_line=inputs["start_line"], end_line=inputs["end_line"]
)
```

This function definition belongs in the associated class-22 component, **not** the ToolSkill.
This invocation is not a second preload body or a fresh name-based export lookup.
The ordinary retained runner supplies typed local inputs to the selected export;
legacy callers must migrate rather than assume the same contract. The Skill's
association maps `path` to `path` and `start_line` directly to `offset`;
it declares only `limit` as computed from `start_line` and `end_line`. These are
exactly the mappings in skills.md's association example. Metadata documents
computation; approved PythonCode performs it.

The Recipe then supplies:

1. Its declared path/start/end inputs and verified capture/type-validation layout.
   Decimal captures need an explicit supported conversion to integer inputs;
   regex refinement alone returns strings. Follow skills.md's interval command
   restrictions and bind any pure conversion step's integer results explicitly.
2. One Rust component step including the compatible ToolSkill UUID.
3. The immediately following Orchestrator component step including the PythonCode UUID.
4. An explicit typed result handoff and separate next usage, such as reply posting.

Do not add a reply call to the file-reading Skill or descriptor. Reply posting
has its own binding/usage and actual adapter contract.

### D. Check concrete expected behavior

For a permitted text fixture `alpha\nbeta\ngamma\ndelta\n`, inputs
`start_line=2`, `end_line=3` produce one call with `offset=2`, `limit=2`.
The source-derived expected Tool payload is:

```json
{
  "content": "     2│ beta\n     3│ gamma",
  "total_lines": 4,
  "lines_shown": 2,
  "truncated_by_default": false,
  "path": "/workspace/notes.txt"
}
```

Verify this through the real supported host path before calling the combination
validated. Missing/wrong-type inputs, `end_line=2147483648`, zero, reversed
intervals and invalid computed limits must fail before Tool dispatch. Quotes or
Python-looking characters in a path remain data; the Tool may reject the path
under its actual filesystem rules. A successful empty selection beyond EOF is
different from denied access or a failed read.

## 11. Author a new ToolSkill: follow this order

1. **Define the usage.** State one existing Tool operation and why the current
   binding cannot be reused. If only workflow order or input phrasing changes,
   change the Recipe rather than duplicate the binding.
2. **Inspect the Tool.** Read registration, actual Rust parameters, adapter,
   result/errors, effects and technical constraints. Resolve identities and
   confirm implementation availability. Record every discrepancy.
3. **Complete section 5's design record.** Declare exact parameter/default/null
   rules, recursive contracts, numeric bounds and associations. Identify which
   contracts the actual structured store/consumer can represent.
4. **Prepare metadata.** Use a valid name and concise descriptor; identify the
   Tool and operation. Keep Python execution, workflow decisions, dynamic
   per-task values and grants out. Do not insert invented fields or formats.
5. **Prepare the usage components.** Reuse compatible Skill/PythonCode or author
   the missing ones. Establish the explicit stable-UUID association and proposed
   own functional review subject. One ToolSkill alone does not complete a Skill.
6. **Define a verification workflow.** Pair one Rust binding step and its one
   executable step; provide typed inputs and expected outcomes. Cover missing
   references, invalid parameters, denial, Tool failure, bad results and update
   races as relevant. Use the actual host/kernel/runner, not prose simulation.
7. **Validate before ordinary exposure.** Changed installed-instance authored components
   need trusted Q1/behavior/human Q2; shipped first-party combinations use controlled
   system-seed integrity/Q1/behavior qualification without extra installed-instance
   human Q2. Source/status labels prove neither provenance nor approval.
   Trusted draft validation uses its explicit constrained environment and kernel
   checks; do not expose drafts through ordinary matched tasks to test them.
8. **Record evidence and activate coherently.** Use supported component stores,
   approval records and binding/registration paths. A `validated` string or
   successful metadata insert is not exact-combination approval or loading.
9. **Verify task selection.** New tasks select the coherent activated versions;
   running/suspended tasks retain their old bindings/artifacts. Missing support
   is implementation work, not permission to mutate an approved original.
10. **Report the outcome precisely.** Give identities, actual contracts,
    observed evidence, activation/binding status and unresolved runtime gaps.
    A Markdown descriptor is not an activated ToolSkill.

A Recipe can author new ToolSkill metadata using existing component-management
primitives where supported. Creative/model-assisted composition is Tier 1;
deterministic serialization of already validated metadata does not itself need an
LLM. Creating the descriptor requires the applicable review/approval, not Rust
compilation of the metadata. Editing a Rust seeder or embedded packaged content
can still require rebuilding and integrity checks under the development policy.
If the Tool itself is
genuinely missing, follow tools.md: an existing build/compiler or shell Tool may
build its Rust artifact, but compilation does not approve, register or activate
it. A running task does not silently acquire that newly created component.

## 12. Acceptance matrix and final checklist

These are required expected outcomes, not claims of passing runtime tests.
Apply relevant cases at the required integration/activation milestone and reuse
still-applicable evidence. Do not rerun the whole matrix after each edit or
create duplicate tests for outcomes already established through the real caller.
Missing prerequisites or skipped/zero selected required tests are unverified,
not passed. Scope conclusions to draft validation, ordinary activation or release
acceptance as actually established.

| Case | Required outcome |
| --- | --- |
| Binding prepared without a Tool call | No Tool effect; no grant created |
| Valid approved binding/usage | Correct pinned implementation receives exact typed arguments |
| Rust binding has no matching execution usage | Required authoring validation rejects the incomplete workflow |
| Missing Tool/ToolSkill or wrong component class | Assembly fails explicitly before effects |
| Unsupported callable or unavailable artifact | Fail before dispatch; no guessed alias/latest handler |
| Schema, fixed selector or computed-argument mismatch | Reject incompatible combination; invalid actual values never reach the Tool |
| Missing/null/default cases | Exact declared behavior; no silent replacement of invalid values |
| Nested invalid value or oversized number | Recursive/transport validation rejects before effect |
| Hostile input string | Python source/checksum unchanged; input remains data |
| Block after binding/wait or through an old alias | Next dispatch refused under the same Tool's current policy |
| Metadata include cycle/conflict | Explicit failure; no partial expansion or silent skipping |
| Individually approved A providers | Require own function approval, compatibility and unambiguous technical selection; no new extra combination approval in the qualified successor |
| Newest active versions incompatible or lacking applicable own A or exact S/legacy evidence | Assembly fails before effects; no silent downgrade or direct Tier-2 replay; acknowledge the repair handoff before query reclassification |
| Authored versus trusted system-bootstrap approval | A requires own Q1/behavior/human Q2; only verified S permits null q2_ref for its exact usage, with independently qualified prerequisites |
| Authored proposal merely labelled system/validated | Label does not qualify for trusted bootstrap or bypass human Q2 |
| Activation while a task waits | Old task retains old selection; new task selects coherent approved replacements |
| Malformed output or failed later reply | Stop/handle explicitly; do not replay the completed effect |
| Timeout/crash after possible effect | Preserve counts/effect status; safe reconciliation, no automatic full replay |
| Stale/cancelled attempt | No new dispatch/reply or shared unrelated state |
| Shell/spawn_subagent usage | Tier 1 regardless of descriptor name, seed provenance or approval |

- [ ] Exactly one Tool binding is described; no workflow is hidden inside it.
- [ ] Existing descriptors were searched and reused where compatible.
- [ ] Tool UUID, capability ID, callable, adapter and implementation identity agree.
- [ ] Parameter/result contracts match source and the actual supported host boundary.
- [ ] Usage schemas, defaults, nulls, nested fields and numeric bounds are explicit.
- [ ] Parameter templates stay metadata; runtime values never become Python source.
- [ ] ToolSkill metadata and associated executable PythonCode are separate components.
- [ ] Recipe component steps each contain one UUID and obey binding/execution pairing.
- [ ] Required internal dependencies are resolved, validated and pinned.
- [ ] Changed own A functions have Q1/behavior/human Q2; S exact usages retain verified bootstrap/integrity/behavior and prior Tool/ToolSkill qualification.
- [ ] Source/status labels are not used as approval evidence or to bypass authored human Q2.
- [ ] IBS checks structured approval records, not semantic prose at task startup.
- [ ] New immutable versions leave old running/suspended selections available.
- [ ] Incompatible or unapproved newest active combinations fail explicitly; new tasks never silently downgrade or directly replay as Tier 2. Associated query reclassification requires acknowledged repair custody.
- [ ] Live global policy, technical limits and freshness apply to every actual dispatch.
- [ ] Retry/effect reconciliation follows skills.md and tools.md; no hidden retries/grants.
- [ ] Tier restrictions and the initial actual-No-Match rule remain intact; failed-query reclassification uses the acknowledged repair handoff.
- [ ] Actual store, registration and runner support is verified and gaps reported honestly.

Ordinary prose needs review, link/format checks and `git diff --check` rather
than Cargo alone. This guide is also a packaged reference; a new runtime package
must satisfy the applicable seed/integrity contract for changed embedded content.
Actual components and runtime changes need their schema, approval, integrity and
behavioral evidence. Editing the guide establishes none of those runtime claims.
Read `LOCAL_TEST_ENV.md` if present before remote tests or provider setup.

## References

- [Recipe architecture and actual IBS schema](recipe.md)
- [Skill definition, recursive schemas and exact association/approval contracts](skills.md)
- [Tool definition, policy identity, implementation retention and recovery](tools.md)
- [Final simplified-v3 architecture](simplified_v3.md)
- [Development validation policy](docs/development-policy.md)
- [Historical built-in inventory](docs/archive/builtin_stuff_v3.md)
- [Original ToolSkill table migration](crates/brassclaw_pg/migrations/V037__reborn_tool_skills.sql)
- [ToolSkill syntax and structural metadata migration](crates/brassclaw_pg/migrations/V070__reborn_tool_skills_syntax.sql)
- [Current ToolSkill insert/lookup store](crates/brassclaw_reborn_composition/src/pg_tool_skill_store.rs)
- [Current built-in component seeders](crates/brassclaw_reborn_composition/src/builtin_bootstrap.rs)
- [Current retrieval projection](crates/brassclaw_engine/src/memory/retrieval_source.rs)
- [Current IBS persisted data-model types](crates/brassclaw_engine/src/types/ibs.rs)
- [Current IBS builder](crates/brassclaw_engine/src/memory/instruction_builder.rs)
- [Retained typed binding preparation](crates/brassclaw_engine/src/memory/retained_tools.rs)
- [Exact retained association review preparation](crates/brassclaw_engine/src/memory/retained_reviews.rs)
- [Current composer](crates/brassclaw_engine/src/memory/composition.rs)
- [Current compose/run host bridge](crates/brassclaw_engine/src/executor/orchestrator.rs)
- [Current file-read implementation](crates/brassclaw_first_party_extensions/src/coding/file.rs)
