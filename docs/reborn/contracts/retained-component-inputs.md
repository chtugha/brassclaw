# Retained component input metadata

> **Current profiles and successor target:** the exact retention/review formats
> and original inspected scopes below are preserved. Their existing authored
> exact-combination requirement is an implementation profile, not the new A
> functional-approval target. See the open successor at the end; it creates no
> new supported JSON field or approval API.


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
It accepts no executable Python payload. Declared source-text strings are typed data only under the exact qualified command grammar; this creates no source-inspection Skill or universal escaping rule. It has no direct Monty/IBS/Rust Tool execution connection;
the existing chat ingress, matcher and Recipe runner remain unchanged. No component or
per-call Q1/Q2 is created; only eligible usages are exposed. See [the complete interface contract](../../../skills.md#preloadable-function-interface-binding-v3-target).
Selected retained loader/store/runner support is implemented; this contract
does not certify every workflow or the complete migration. See
[the current implementation status](../../implementation-status.md).
Current-source observations and historical step-body examples below must be
migrated to this interface before being accepted as updated v3 implementations.


The append-only `component-revision/1` envelope stores an exact immutable
`document` and stable UUID dependencies. It does not activate a component or
establish Q1, human Q2, combination approval or Tool implementation availability.
The Recipe document retains the actual `variants` and `step_descriptions` schema
from [recipe.md](../../../recipe.md). The following metadata is a new supported
retention-document interface; legacy Recipe/PythonCode INSERT APIs do not accept
it and existing rows are not automatically migrated.

Each retained PythonCode document declares `input_contract` and
`result_contract`, using the recursive contracts from
[skills.md](../../../skills.md). These declarations are checksummed together
with `content` and dependencies. A Recipe document adds `input_layouts`, keyed
by embedded `variant_key`. Its selected value has exactly:

```json
{
  "format": "recipe-input-layout/1",
  "task_inputs": {
    "value": {"type": "string", "required": true, "checks": []}
  },
  "steps": {
    "0:1": {
      "text": {"kind": "task_input", "reference": "{{vars.value}}"}
    },
    "0:2": {
      "previous": {"kind": "result", "step_id": "0:1", "path": ["text"]}
    }
  }
}
```

`steps` covers exactly the selected orchestrator steps and each step's declared
local inputs. Binding records have one of these exact shapes:

- `{"kind":"task_input","reference":"{{vars.name}}"}` uses the whole-value
  grammar from recipe.md. User values are never parsed as references.
- `{"kind":"constant","value":...}` supplies typed constant data.
- `{"kind":"consumer_default"}` requires a valid declared consumer default.
- `{"kind":"result","step_id":"0:1","path":["field"]}` selects an earlier
  result or required object field path. Empty `path` selects the complete result.
  Forward references, optional fields without guards and list indexing are not
  supported by this straight ordered layout.

`prepare_retained_inputs` reads contracts and declarations from the same
`RetainedRecipeInstruction` snapshot and checks complete mappings and compatible
data edges before execution. Concrete task and step input binding applies defaults
only to missing values. Concrete result validation never invents data. Technical
capacity errors reject the whole input; they do not truncate it. Monty owns the
task inputs and result context and resolves the prepared references; host adapters
must validate concrete values against these retained contracts before dispatch.

`bind_variant_example` captures only an example present in the selected immutable
variant, requires complete prefix/suffix and every positional separator, and uses
the authoring guide's first-separator convention from left to right. It accepts
no raw-slot fallback, undeclared/duplicate names or replacement of already
supplied task inputs. Refinement must match the whole slot and use only the
declared named group, if any. Strings remain strings; reviewed logic components
perform explicit numeric/boolean conversion. Capture regexes are compiled once
during preparation under technical limits of 64 captures, 32 KiB compiled regex
and 8 KiB DFA cache per capture. This does not select a mutable intent record or
establish that an example passed behavioral review.

`monty_flow` emits the existing `recipe-flow/1` data interface. It retains ordered
step identities and prepared references and returns the last declared result;
the global Python helper executes that flow using the composition response's
bound `inputs`. Technical node/path capacity is checked before handing it over.
`prepare_retained_unbound_program` uses the existing typed composer over exact
retained PythonCode bytes. Tool workflows and nested code require their exact
artifact/assembly adapters; this constructor explicitly rejects those cases.

`prepare_retained_tool_program` prepares a Tool workflow without loading or
dispatching an implementation. A retained ToolSkill document's `binding` has
exactly these fields:

```json
{
  "format": "tool-skill-binding/1",
  "tool_uuid": "<stable Tool UUID>",
  "callable": "host.post_reply",
  "capability_id": "post_reply"
}
```

The retained Tool document declares the same explicit `callable` and
`capability_id` plus its recursive `input_contract`. The ToolSkill declares the
Tool UUID in its dependency set. The Recipe's explicit IBS Tool binding agrees
with that mapping, uses empty `params` and `error_policy:{"policy":"fail"}`:
binding supplies availability, while executable Python supplies actual arguments.
Legacy substitution, Ignore/Fallback and implicit retries cannot prepare a v3
binding. The durable retry/effect adapter must implement the separate failure
contract before retry policies are admitted.

The same retained graph must contain exactly one matching Skill association for
each ToolSkill/PythonCode pair. Its PythonCode input/result contracts agree with
the association, and its declared arguments fit the primitive's retained input
contract. The prepared binding retains all four exact component references and
the original association bytes, keyed by the executable step. It validates
actual Python arguments against the usage and primitive contracts. Nested code
still needs its separate retained assembly adapter. No mutable path-based load
directive is emitted. Preparation does not establish Q1/Q2, combination approval,
an implementation handle or Tool permission; the global host must resolve those
independently before exposing the callable.

This interface currently supports straight ordered dataflow. Guarded control
trees, active-catalogue matching, full component assembly, trusted catalogue activation,
exact Tool artifacts and the ordinary global production task adapter still need
their separate implementation and acceptance. Passing draft preparation tests is
not production cutover or proof of behavioral approval.

`RetainedToolBinding::combination` identifies the complete selected dependency
closure of its Skill usage, including the Skill owner. It excludes unrelated
Recipe steps. Repeated uses of the same Skill share the closure; a technical
aggregate limit rejects oversized combination metadata without truncation.
In the current exact-review profile and the retained S usage contract, an
approval declaration must match this exact combination and resolve trusted
successful evidence. The successor A path instead checks own function approval
and proven interface compatibility; the technical exact task closure remains.
The owning reader must implement that distinction before new-profile publication.

`RetainedRecipeExecution` is a step hosting primitive, not a workflow selector
or approval service. The global Monty helper requests a selected step and passes
its prepared concrete `inputs`. The primitive verifies retained code/contracts,
uses one task-owned child context and handles mechanical worker boundaries.
Its Tool port must retain the exact implementation and use the actual kernel,
current policy, admission fencing and durable effect adapter. Unsupported retry
policies are rejected. Actual host answers, worker errors and command-ledger
origins remain private evidence after a later failure; they are not replay grants.
An execution/output failure or a dropped active feed prevents further feeds on
that execution. Instance settlement must release/reconcile actual contexts and
started host operations. This primitive does not certify those durable gates.

`PgComponentRevisionStore::read_exact_in_transaction` lets the catalogue owner
read exact revision bytes in the same repeatable-read/serializable view used for
matching, active selection and approval resolution. It rejects weaker isolation
and leaves commit/rollback with that owner. It supplies no active/latest lookup
or approval conversion for legacy validated rows.

## Immutable authored review record retention

`V102` adds append-only `reborn_skill_association_approvals` and
`reborn_component_review_evidence`. These stores have no arbitrary evidence
authoring API and do not import legacy `validated`, `source=system` or
`q2_actor` markers as v3 evidence. Exact human association decisions now have the
operator-only ingress described below. Ordinary trusted validation, whole-workflow
review and controlled system-bootstrap integration remain work.
A database/storage fixture is not observed behavioral acceptance or human review.

`association_review_store::retain_authored_association_reviews` reads the exact
`skill-association-approval/1` bytes and referenced immutable evidence in the
caller's repeatable-read/serializable transaction. This adapter addresses
references using canonical non-nil UUID strings. It checks the complete selected
usage graph against the actual immutable revision rows in that same view, then
checks Q1, every behavioral record and human Q2 against that exact combination.
Missing/failed evidence, wrong classes/revisions/checksums, overlapping stage
identities, duplicate behavioral references and mismatched Q2 review sets fail.
This authored reader does not supply the separate system-seed integrity/behavior
producer adapter. Qualified installation usages use their actual installation
owner; this original V102 authored-reader boundary neither certifies general
seed coverage nor declares every separately supported S usage unavailable.
No automatic downgrade to authored or legacy receipts is allowed.

The infrastructure evidence envelope `component-review-evidence/1` has exactly:
`format`, `evidence_id`, `kind`, `validation_mode`, `association_checksum`,
`components`, `succeeded`, `report`, and `reviewed_evidence`. For this authored
reader, kinds are `q1`, `behavior` and `human_q2`, mode is `authored`, and a
successful record must contain a structured report. Components use the exact
four-field references from `skills.md`. Q2's `reviewed_evidence` must equal the
Q1 plus complete behavioral-reference set of its approval. Other stages carry
an empty set. This envelope stores provenance supplied by the trusted producer;
its shape or a self-authored success report cannot establish that provenance.

Record SHA-256 covers exact bytes. SQL rejects updates, deletes and truncation.
The reader retains actual approval, evidence and selected revision bytes privately;
they are not model-visible state. Technical aggregate capacity rejects the whole
read rather than dropping records. This primitive does not activate a catalogue,
validate Recipe/pure-logic meaning, verify native implementation artifacts or
issue a Tool grant.

`memory::retained_reviews::retain_prepared_tool_reviews` connects IBS's prepared
bindings to this record reader. Its exact approval-ID map must cover precisely
the selected Skill usages, with no missing, unrelated or reused approval IDs.
Repeated uses retain one record set for that Skill's complete selected closure.
Only a consistent selecting transaction is accepted. Ordinary catalogue/admission
wiring must additionally enforce producer provenance, Recipe approval and active
generation; the draft behavioral-validation path does not imply those gates.

## Stable Tool identity and live policy

`LiveStableToolPolicy` supplies the existing kernel authorizer port using rules
keyed by stable Tool UUID. A trusted capability-to-Tool mapping and all technical
rules are published together at one revision. All retained versions and registered
aliases mapped to a Tool read the same live allow/block rule. Missing mappings
fail closed. Binding preparation can compare `tool_identity(capability_id)` with
the retained Tool UUID before supplying an implementation.

Publication cannot remove an existing mapping or reassign it to another Tool.
A running/suspended task may still retain that capability's implementation;
blocking changes the Tool rule rather than detaching its old dispatch identity.
Proven-drained mapping reclamation and durable settings publication remain
separate lifecycle work. The mapping is trusted registration data, not evidence
that two differently named primitives implement the same approved operation.
The ordinary production policy/store cutover and artifact/ABI verification still
need their acceptance; this source does not certify that cutover.


## Matching and IBS in one database view

`resolve_intent_in_transaction` reads intent matching in its caller's
repeatable-read/serializable transaction, without committing or mutating score
telemetry. Ordinary `resolve_intent` still increments the selected row. SQL and
snapshot failures remain errors, never No-Match. This lookup does not establish
an activated v3 catalogue or migrate legacy intent rows to approved generations.

`compile_matched_retained_recipe` links that exact match to one embedded variant
in the retained Recipe revision using its exact intent expression and step link.
Absent/mismatched metadata, non-Recipe results and multiple compatible-looking
variants are explicit errors. A shared link does not identify an input layout;
the compiler must not choose the first variant or reread latest. It retains the
existing variant, link, selected order and revision graph through actual IBS.
Approval, activation and actual implementation checks remain separate gates.

Legacy disambiguation now verifies the stored row UUID, component UUID/class and
scope under a row lock, commits scoring, and returns the actual template/link.
Ranking limits distinct workflows after deduplication/spread filtering, so many
matching templates cannot hide a different workflow. Candidates carry row/link
identity through the host/PKR JSON mapping. None of this authorizes a resume to
rematch an already selected v3 task.


## Durable stop-only selection and invocation evidence

`PgMontyAdmission` retains a Recipe's exact revision, embedded variant, input
layout, selected order, workflow classification and full component references
before an executable feed. V103 stores this selection immutably by run and Recipe
UUID. Exact repetition is idempotent; a changed selection is rejected, including
at a step that has not executed yet. A different Recipe in the same run has its
own selection and local step namespace. This stores selection, not approval.

The retained executor supplies its actual task handle and selected step to the
trusted Tool port at the observed child HostCall. `begin_tool_invocation` locks
and checks the real turn claim and admission, verifies the unchanged selection,
then commits exact binding/association references and arguments before dispatch.
The unique run/Recipe/step key fences a repeated flat invocation, including an
uncertain prior call. Only initial `stop`/`max_attempts=1` is supported. Repeated
workflow occurrences, retries and durable deduplication require their separate
logical invocation/continuation contract; these records do not authorize them.

`record_answer` persists the actual Return/DomainError/TerminalError before child
resume or output validation. Its private original-address handle may record a
late answer after cancellation. Exact answer repetition is idempotent; a changed
answer, reset, deletion or truncation fails. Storage failure retains an uncertain
dispatch intent and never grants replay. The instance owner must keep the actual
host answer until persistence/reconciliation succeeds. SQL and host errors stay
classified; arguments and private keys have no diagnostic/model-visible surface.

The native behavioral caller exercises actual PostgreSQL, IBS, the global Monty
Recipe helper, its child execution and the real JSON kernel handler. It preserves
a successful Tool result through failed output validation, cancellation and a
later live-policy denial. A separate actual-database failure case rejects answer
persistence after the real Tool returned, then stores its late original result.
These are unapproved draft validation paths, not ordinary application acceptance.

Trusted review/activation and implementation provenance remain required. The
normal global task factory must invoke selection retention before the first
feed, integrate the journal with the actual dispatch adapter, and retain task
snapshots/approval IDs through waits and recovery. This prerequisite supplies
neither a production factory nor a claim of completed external effects.


## Contained executable source preflight

`RetainedRecipeExecution::new` requires an `Arc<InspectedRetainedProgram>` made
by actual contained inspection of that exact retained program. Every use is
checked against its prepared binding; repeated uses of one immutable code
revision share one inspection. The currently supported adapter accepts pure
logic with zero host calls and single-Tool steps with one matching direct host
call. Dynamic host access, unsupported imports/intrinsics, missing result stores
and unbound/multiple call sites fail before executable feeds. Unsupported
dependent-chain binding coverage remains an explicit adapter limitation, not
an authoring prohibition. Actual worker errors retain their original source
and receipt privately.

The immutable inspection can be shared across task hosts. Parser observations
do not prove reachability, global result assignment, behavior or prose/code
agreement. Q1 semantic review, real behavior, human Q2, catalogue activation,
actual Tool implementation provenance and live kernel policy remain separate.

## Task-owned composition ports and routing membership

`GlobalRecipePorts` retains the catalogue owner's exact inspected selection and
returns an opaque program reference, ordered step IDs, typed inputs and the
compiler's `recipe-flow/1`. Only Monty chooses and invokes the next step. The
adapter verifies that reference and step, retains the actual child executor and
checks durable admission and instance ownership. It currently supports flat,
stop-only execution; retry/repeated occurrences require their durable addressing
contract before activation. Selection retention precedes the first executable
feed. State lookup locks do not span provider or Tool waits.

The global driver supplies the actual admitted input to its ports factory. Its
failed-attempt settlement transfers the actual `TaskControl` alongside host and
receipt, keeping child/Tool reconciliation evidence alive. This is still a
private cutover candidate, not ordinary runtime startup wiring.

`RetainedIntentEligibility` and `resolve_catalogue_intent_in_transaction` filter
exact Recipe/step-link/example membership before ranking and disambiguation.
They require a consistent selected revision set and reject capacity overflow
without truncation. Eligibility is a routing filter, not approval or activation;
the production owner must derive it from a verified coherent active catalogue.
Drafts are excluded before matching. Active catalogue corruption remains an
explicit technical error, never permission to silently drop a workflow.

The native task-port regression uses an explicitly unapproved JSON draft. Both
real Tool operations return results valid under its component schema. That draft
has no reply-posting step, so its pairing with the chat entry fails completion
validation and makes zero model calls. This checks containment of an incomplete
draft, not a failure of an approved Recipe or IBS. The same global service then
processes another actual No-Match task successfully.

## Observed behavioral review records

`RetainedRecipeExecution::new_for_behavioral_validation` enables observations on
the same actual child/Tool execution path. Normal execution avoids the additional
fingerprinting. Only the executor constructs observations: bound typed inputs,
actual dispatch arguments, actual answer variant/content and a schema-validated
result or classified step failure. A dropped future remains unsettled. Missing,
pending or technically unrecordable observations cannot produce a behavior case.
Actual host answers and transport evidence remain retained independently.

The private `BehavioralReviewSet` producer compares authored expectations with
those observations and derives each case's pass/fail. Mismatched expectations
produce failed evidence, never a caller-selected successful flag. A deliberate
failure-case expectation can pass when the actual classified failure agrees;
that is a passed test case, not successful Tool/task execution. Repeated uses
share one exact Skill-association combination record. The report expressly
claims neither semantic approval nor complete Recipe/chat completion.

Records retain fingerprints instead of raw runtime data. Full Tool values remain
in the actual durable journal. `typed-value-sha256/1` hashes a domain prefix,
type tags and length-framed values, sorting object keys without coercing numbers
or conflating missing/null. `port-answer-sha256/1` additionally distinguishes
Return, DomainError and TerminalError. Value bounds are checked before recursive
fingerprinting; capacity failure remains explicit. These are review fingerprints,
not component revision checksums or Tool permission.

The producer's common persistence path verifies the entire actual immutable
revision graph and atomically stores exact evidence bytes. Failed/uncertain
commit retains the original record IDs and bytes for idempotent recovery.
Review provenance still requires a trusted validation owner selecting the actual
kernel/implementation adapter; executor observations alone cannot prove that an
arbitrary supplied port was such an adapter. Human Q2, Recipe/pure-logic review,
trusted system-seed provenance and coherent catalogue activation remain separate.

## Exact human association decisions

The existing RecipeStore/RebornServices facade exposes two operator-only POSTs:
`/api/webchat/v2/skills/{skill_id}/association-review` and
`/api/webchat/v2/skills/{skill_id}/association-approval`. The former selects actual
Q1 and behavioral evidence IDs, reads their exact immutable usage closure in a
repeatable-read transaction and returns `human-association-review/1`. It includes
complete revision, association and evidence bytes; capacity overflow is an error,
never a shortened view. Its SHA-256 covers the domain prefix
`human-association-review/1\0` and the complete serialized view. No latest-row
lookup substitutes a newer draft.

The decision includes the same selection, view checksum, stable approval UUID and
explicit semantic-review note. Actor identity comes exclusively from operator
authentication. Unknown body fields, failed evidence, a changed view or reuse of
the ID for a different decision are rejected. An exact retry retains identical
IDs and bytes. The Q2 ID is deterministically derived from the approval ID.
Q2 evidence and `skill-association-approval/1` are inserted in one transaction;
a failed commit creates neither record. After an ambiguous commit the client must
retry the original request, never infer failure and create a replacement ID.
The panel retains that request while mounted; a browser reload is not a durable
decision-recovery mechanism.

Composition restricts these and existing provider/model operator routes for each
request, including implicit HEAD reads. A CompositeAuthenticator delegates
operator authentication only to operator-capable branches. An ordinary signed
user session cannot inherit instance-token authority because both authenticators
are mounted. No additional tenant/project/feature role is introduced.

This approval covers one exact Tool usage, not a Recipe, protected root or entire
workflow. The receipt expressly returns `catalogue_activated=false`. Actual
trusted validation provenance, artifact identity, coherent activation, live
kernel policy and ordinary global startup remain independent gates. The API
cannot turn an arbitrary successful JSON report into trusted Q1 evidence.


The retained leaf preparation paths accept the persisted PythonCode default
`includes: []` and null dependency registry, as well as an omitted include field
in a minimal immutable document. They reject malformed include types, nonempty
includes, declared dependencies and non-null registry metadata before execution.
An empty list declares no nested code; this compatibility change supplies no
recursive assembler or permission to discard a declared dependency graph.

## Open successor — own A evidence with exact retained selection

After bounded BUILD-014 acceptance, the existing Validator Steps2/3/8–10 and
Composition/Simplified owners implement the target from
[skills.md](../../../skills.md#own-functional-approval-and-successor-compatibility)
in place of contradictory still-open general A combination-review work. There
is no requirement to complete that superseded design first. Accepted packages,
original records, strict existing formats and valid old exact profiles keep
their meaning; no in-place extension of their bytes.

For A, own functional records identify the changed revisions and their complete
rule/behavior/human-Q2 evidence. Skill and implementing PythonCode share one
functional subject; unchanged counterparts and already approved dependencies
are context, not new approvals. One existing submission/work/approval owner
coordinates changed roots, per-root CAS and atomic verdicts. A compatible
successor preserves needed consumer interfaces without new consumer submissions
or approvals. Technical relationships and actual selection checksums remain exact.
Current code/association-schema equality is an actual reader restriction: only
qualified directed required/provided contract checks replace it for the new A
profile. Unknown fields/coercions remain errors; same types prove no semantics.

S retains exact per-Skill usage evidence after independent prerequisite Tool,
then ToolSkill qualification and joint Skill/code behavior. The closure list
identifies tested revisions; it cannot confer missing individual approvals.
S stays outside normal authored Q1, with verified integrity/behavior and no
additional installed human Q2. Mixed graphs retain each revision's provenance;
compatible shapes do not transfer exact S evidence to changed partner bytes.

The existing publisher connects prepare/selection/approval/deployment/restore,
private review, task/child/wait and applicable Prefix/MCP readers before new A
publication. New tasks choose coherent active successors; old selections retain
actual artifacts. A task manifest records selection, not new approval. Compatible
updates create neither consumer Q1/Q2 nor per-call reviews. Live policy/fencing,
exact error handling and original evidence custody remain independent.

Recipe-own workflow evidence and shared ToolSkill selection consume these same
records, not another writer. Current tuple lookup has no export-name key; only
actual unambiguous usage selection is supported until its existing owner qualifies
any needed successor. All new-format/reader work is an open owner task consumed
by the next open production cutover, not implemented by this document.
