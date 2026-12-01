> **Contract navigation and intentional packaged references (F17):** Component contract ownership: [recipe.md](../recipe.md), [skills.md](../skills.md), [tools.md](../tools.md), [toolskills.md](../toolskills.md). Summaries route readers; they do not create competing contracts. Some repeated teaching is deliberately retained because the installation owner embeds these documents and the four guides as separate immutable references. Reconcile shared wording at its owner; remove an embedded copy only with qualified consumer/packaging evidence. These source edits alone do not claim installed uptake.

# Development reasoning and validation policy

> **Policy reviewed — 2026-10-24:** use [the combined implementation and ownership
> index](implementation-status.md) for implemented boundaries, applicable validation and remaining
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

## Scope and precedence

This is the authoritative policy for development iteration and validation.
Read it before changing behavior. Root and crate guides provide architecture,
contracts and commands; their command lists are not a checklist to run after
every edit. This policy supersedes older blanket development test/lint rules.
Subsystem acceptance criteria, kernel enforcement, Q1 and human Q2 remain
binding. The root disk-space checks, cleanup thresholds and NVMe target rules
are unchanged. Development reasoning and tests do not grant component approval
or permission to activate or deploy a component.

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
Many Recipes may reuse the same approved usage. MCP exposes only explicitly
selected usages of already existing, active and approved Skills. Create or reuse
a qualified MCP-call Recipe or compatible existing variant only for such an
existing Skill usage; it exposes that usage, not a new Skill or capability.
Publication requires that Recipe/variant to be available, activated and approved
with its command and typed input/result contract. Reference/test workflows do
not imply MCP publication. MCP tools/list derives from these qualified
mcp-call-skill-recipes, not raw Skill rows, raw Rust Tools or arbitrary task
workflows. Internal/private Skills are not automatically exposed.
Keep the server always running; Kohai connects/advertises to the
provider after final prefix addition just before sending a prompt, then
disconnects that request on the complete answer. Refresh discovery at
startup/restart and qualified Skill/Recipe catalogue changes. Existing calls
keep their advertised contract and normal chat task snapshot.
MCP tools/list gives its exact sentence, variable positions/types, escaping and
valid examples; the model sends the completed command for intent matching.
MCP accepts the completed listed command, opens a new ordinary chat, sends it
as a user message, forwards the correlated chat result and closes the chat.
It accepts no executable Python payload. A source-text string is permitted only
as a declared typed data argument of such a published Skill usage, under its exact
qualified command grammar. This data rule neither establishes an available
source-inspection Skill/Recipe nor introduces universal escaping. MCP has no direct
Monty/IBS/Rust Tool execution connection; the existing chat ingress, matcher and
Recipe runner remain unchanged. No component or
per-call Q1/Q2 is created; only eligible usages are exposed. See [the complete interface contract](../skills.md#preloadable-function-interface-binding-v3-target).
Selected retained loader/store/runner support is implemented; this contract
does not certify every workflow or the complete migration. See
[the current implementation status](implementation-status.md).
Legacy step-body implementations must be migrated to this interface before
being accepted as updated v3 implementations.


## Recipe architecture checks

For component changes, read the four ground-truth guides:
[recipe.md](../recipe.md) for workflows and persisted IBS syntax,
[skills.md](../skills.md) for usages, associations, recursive contracts and retries,
[tools.md](../tools.md) for primitives, retained implementations and live policy,
and [toolskills.md](../toolskills.md) for binding preparation. These component
contracts and the binding targets in [simplified_v3.md](../simplified_v3.md)
take precedence over historical examples and older subsystem descriptions of
scoped authorization, operation approvals or per-chat orchestrator lifecycles.

Verify that each component step references exactly one stable component UUID,
and that internal PythonCode composition, typed bindings and result handoffs
follow the four guides. Matching and IBS/composition must use one
consistent activated, approved catalogue generation. Pin the matched Recipe
UUID/revision/checksum, embedded variant identity, exact `step_link`, selected
step order, input layout, all component/transitive dependency revisions/checksums,
association approval identifiers and actual retained Tool implementations with
their adapter/ABI contracts. BuildInstruction remains ephemeral; preserve its
selection through the supported durable task snapshot/continuation contract.
Running/suspended tasks, children, retries and resumption retain that selection;
replacement does not invalidate it or permit a fresh latest lookup. Missing or
incompatible newest active combinations fail before effects, without silent
downgrade or Tier-2 fallback. Current global Tool policy is checked independently
before every dispatch across all retained versions and aliases.

Distinguish own functional approval, exact shipped usage qualification and task
selection. The binding successor contract is
[skills.md](../skills.md#own-functional-approval-and-successor-compatibility).
Installed-instance authored changes (A) require complete own Q1/behavior/human
Q2. Skill and implementing PythonCode share one functional review with separate
immutable IDs; an unchanged approved partner/dependency is context, not a new
candidate. Compatible successors preserve still-needed consumer contracts;
unchanged consumers retain their approvals without an extra A combination review.

Controlled shipped `system_seed` qualification (S) retains exact Skill usage
evidence after independently qualified Tool, then ToolSkill prerequisites.
It needs integrity/Q1/behavior, not additional installed or external human Q2;
its dependency closure does not approve every member retroactively. Provenance
belongs to each revision/usage, including mixed graphs. Source/status labels
cannot establish S or override authored edits. Current exact `/1` authored
profiles retain their original meaning until all required successor readers and
writers support coherent publication. Do not first finish the superseded generic
A closure-reapproval design. Neither approval nor a manifest grants Tool
permission. Documentation alone establishes no implementation or activation.

## Skill/Recipe contract correction and evidence applicability (2026-10-28)

A Skill needs no dedicated Recipe. Distinguish exact usage review, actual consumer/
test workflow qualification, current complete-Recipe deployment and optional MCP
publication. Current source readers already separate usage combinations from
Recipe-owned `mcp_call`; this correction adds no standalone library activation,
broader export inventory or direct execution API. New acceptance cases belong to
their existing validator/composition/prefix/upgrade owners, not a new test service.

Preserve existing workflow IDs, old selections and historical evidence. Updated
generated prose and embedded guides change immutable content/package checksums.
Do not overwrite approved DB revisions, reuse old exact-byte receipts for changed
subjects or claim installed uptake from source edits. Ship reviewed successors
through existing revision/bootstrap/upgrade paths; unsupported upgrade remains an
explicit gap, never a reason to mutate originals or bypass integrity. Reassess only
affected evidence; unchanged execution logic does not require a blanket remigration.

## Shared source and central build ownership (2026-10-30)

**Current global Screen contract — operator update, 2026-11-28:** use the
provided `screen-startscript.sh` / `screen-build-helper.sh` for builds/checks
expected to exceed 60 seconds. On this host they live at `/Volumes/SSDE/brassclaw/`;
always invoke `/Volumes/SSDE/brassclaw/screen-startscript.sh` directly by its
absolute path, without a leading `SCREENDIR=...` assignment or an explicit
`bash`/`sh`/`env` wrapper. Pass literal argument values; build-only environment
variables belong in `--env NAME=VALUE`. The starter selects its private socket
directory and returns `screen_dir`; retain that exact directory for later Screen
queries (where setting `SCREENDIR` is still required). The global command rule
allows this exact absolute starter prefix and subsequent command arguments;
source, scope, lock, resource and validation requirements still apply.
Keep the starter invocation in its own simple shell command. Combining it with
heredocs, assignments or other advanced shell syntax can cause approval matching
to use the entire shell wrapper instead of the allowed executable prefix.
Disk policy checks do not establish the policy already loaded by an active chat.
On daemon 0.171.0-alpha.13.2, the 2026-11-28 investigation found that
`config/batchWrite` with `reloadUserConfig: true` did not refresh manually edited
execution rules in existing chats. A controlled daemon restart loaded the shared
starter rule; a subsequent real Screen run succeeded without escalation or a new
approval. Do not hide stale runtime rules behind repeated exact-command grants.
Respect authorization and active work before a future restart; never replay
other chats' inputs to restore them. See
[the runtime policy validation](validation/2026-11-28-execpolicy-reload.md).
`screen_chat_notify.py` and `screen_daemon_rpc.py` send one final notification
through the shared app-server Unix WebSocket, without Node or a queue fallback.
Desktop must already use the same daemon and have the target chat loaded.
The notifier neither starts a server nor resumes a saved thread into another one.
This supersedes the earlier owner/stream IPC and chat-heartbeat transport.
On this host, after fully quitting Desktop, launch it through
`/Users/ollama/.codex/start-shared-desktop.sh`. The app's explicit
`CODEX_APP_SERVER_WS_URL` selects the existing daemon; the
`CODEX_APP_SERVER_USE_LOCAL_DAEMON` flag alone is insufficient in app 26.1120.50957
when app configuration overrides are present. These are app-launch environment
settings, not `config.toml` keys. Socket access may require sandbox escalation.
Verify the current chat ID before launch, give the session a unique name and keep
its returned state directory and actual Screen socket directory. Startup success
is not build success; after ambiguous startup inspect existing sessions/processes
before retrying. Native target/locks/resource/sandbox rules still apply.

Keep the normal **local** heartbeat at 180 seconds. No alive chat messages are
sent. `status.json` refreshes about once per second and retains `alive_at` and
`heartbeat_count`. While an owned Screen session exists,
do not end the turn. Continue independent work; check `status.json` and available
`notifications.jsonl` roughly every 60 seconds when safely possible, using
`build.log`/`screen.log` for progress. Never interrupt, pause or restart a running
process or blocking tool operation just to meet that interval; wait until the
next safe opportunity. An accepted RPC receipt is not proof the chat received it;
only an actual incoming message proves receipt. Local checks remain necessary.

The five-minute log-silence investigation rule is **active again** under the
operator's clarification, applied to local supervision. Measure from launch or
the last local `alive_at` update, not failed sends. Investigate known delivery errors or
contradictory/stalled status at the next regular check. At completion evaluate
command exit/signal/error and final notification acceptance separately, then
confirm the session ended in the recorded socket directory. `state: completed`
alone precedes the final send and does not prove session closure. Leave foreign
sessions/processes intact. These monitoring rules do not pause implementation.

The helper defers its single final notification while observed tool calls are
active. It reads the loaded target's current metadata and newest-turn metadata
without hydrating its complete body, then pages the exact active turn's items.
An idle conclusion requires all pages; unknown/conflicting lifecycle data or
non-progressing cursors withhold delivery under the existing RPC deadline.
`turn/steer` carries the exact observed `expectedTurnId`. An initially idle
loaded chat receives `turn/start` without model or permission overrides. A rejected
or ambiguous mutation is never replaced by another start or replayed. Build
supervision and signal forwarding stay independent of delivery.
The default quiet interval is 0.3 seconds and the final-notification wait is
600 seconds from actual build completion, configurable through
`--notify-quiet-seconds` and `--notify-final-wait-seconds`. The daemon RPC operation
timeout remains separately configurable. Unknown protocol/tool states withhold
delivery; uncertain sends remain unknown and are not replayed. This does not
make observation and sending atomic or guarantee delivery after app restart.
Continue local status/log checks when a notification is waiting; never interrupt
a tool to make room for its notification. A completed build with pending or
failed delivery remains distinct from successful notification and session exit.

**Global temporary-PostgreSQL test authorization — 2026-11-15:** after an
actual unchanged sandbox syscall denial, the operator has already authorized the
necessary reviewed initialization/start/query/test-data/stop/cleanup commands
for an exclusively owned dedicated temporary cluster. Reuse applicable denial
evidence and request the technical permission through the normal mechanism;
do not add another substantive user question. Changed scripts still need actual
effect review. Keep independent cases sandboxed and reuse passing evidence.
Shared execution needs a concrete common state/fixture reason. This authorizes
no productive/foreign/existing development database, system or sandbox setting,
arbitrary unrelated command, access-check bypass or forced termination. Confirm
orderly server/process exit before removing its own disposable resources; retain
required evidence and investigate/report shutdown failures instead of forcing a
stop under this rule alone. The current global instructions own the full scope.

**Latest operator instruction — 2026-11-14, single leading chat:** the package
orchestrator is stopped. The leading chat now reviews, corrects, validates and
integrates prepared work itself, without delegating corrections or creating new
package chats. Before continuing new B1 implementation, inventory every prepared
package/subpackage/code fragment and integrate those whose required supporting
implementation already exists. Distinguish actual missing prerequisites from work
that merely needs review, repair or validation. Preserve dependency-blocked work
with exact owner/caller evidence; do not hide missing support behind stubs or
claim blocked code is accepted. Afterwards the user's B1 -> B2 -> B3 order remains.

**Operator clarification — 2026-11-16:** keep one implementation agent. Do not
reactivate package agents; compilation and result review are the bottleneck.
Distribute independent required builds/checks across simultaneous Screen/Modal
jobs instead. Each mutable remote source/cache/target has its own serialized
ownership and lock; jobs with different owned environments may overlap with
each other and with local work. Keep immutable admitted inputs and actual
artifact/result attribution separate. Do not duplicate the same running build
or submit dependent runtime acceptance before its required implementation and
artifacts exist. This supersedes the historical one-remote-job restriction
below, not the locks within one mutable environment or the Screen monitoring,
resource, source-review and acceptance requirements.

Stop previously commissioned source work before taking it over. Preserve all
private commits and uncommitted files, current shared inputs and source evidence.
Use real connected review and scoped acceptance; merge only accepted source and
reuse unchanged valid checks. Fully integrated branches may be consolidated after
ancestry/final-source verification, without overwriting newer Main fixes, force
updates or concealing unintegrated deltas. The canonical target, per-environment
serial Cargo lock, Screen, disk gates and inactive-Modal policy remain unchanged.
The two-package-chat instructions below are historical where they conflict with
this latest direction; they do not prevent the leading chat implementing fixes.


### Historical package-chat procedure — superseded where conflicting

The following 2026-11-03 procedure records the former assignment and custody
rules. It does not authorize new package chats, delegation of corrections or a
return to a review-only leading chat under the current 2026-11-14 instruction.
Preserve its existing handoff records, private work and evidence; current build,
integration and source-freeze rules continue below this historical subsection.

**Former instruction — 2026-11-03, two package chats and one supervisor:**
the leading chat assigns bounded implementation packages, reviews their complete
connected changes, performs local validation/final acceptance and integrates
accepted results into `main`. It writes no new implementation code. Review
corrections return to the responsible package chat with concrete findings and
evidence. Previously written leading-chat code is handed over with its exact
validation status; it is not automatically accepted.

Create a fresh user-owned chat for each new package to limit context. At most
two package chats implement concurrently, using the already authorized isolated
Git-worktree approach. A package chat handles only its assigned package and its
review corrections; after acceptance, a subsequent package gets a fresh chat.
Do not add nested delegation. Each package chat must read the current root
`AGENTS.md`, `CLAUDE.md`, `recipe.md`, `skills.md`, `tools.md`, `toolskills.md`,
`path_to_v3.5.md`, this policy, applicable crate guides and its owning plans before
implementation. Report the relevant architectural constraints with the package
handoff; recording hashes alone is not an architecture review.

Package chats commit only their own worktree branches, never edit the leading
checkout, merge/push `main` or run local Cargo. Assigned remote tests require
supported runners under the current Modal policy below. They share
the existing qualified Modal builder, serialized through its controller and
`/private/tmp/brassclaw-modal-build.lock`, including source synchronization,
submission and receipt collection. Use immutable source snapshots, existing
activation/resource/cost rules and one remote job at a time. No independent
manual upload may overwrite another job's source. Eligible necessary Modal
compilation has location authorization under this assignment; small checks do
not justify cloud spending without a credible turnaround advantage. Final test
acceptance remains supervisor-owned.

The leading chat maintains the [package board](development-package-board.md)
with package scopes, owners, dependencies, reserved interfaces/migrations,
commits, review findings and exact acceptance. Shared responsibilities have one
implementation owner. The supervisor retains sole integration/release authority;
receipts apply only to their actual source/feature/artifact inputs. This replaces
the earlier single-agent rule and narrow Codex/Auth exception. It changes only
development coordination, not BrassClaw's product/subagent architecture.

### Current shared-source and validation ownership

The leading repository-root checkout and Git index are the integration tree.
Compile its source directly with one canonical local Cargo target; on this host it is
`/Users/ollama/brassclaw-target`. Native Cargo executions are serial under
`/private/tmp/brassclaw-target-cargo.lock`. Do not restart the retired target2
or mutable validation build mirrors. Never replace current source with an older
frozen projection.

**Independent build environments — user instruction, 2026-11-03:** native and
Modal compilation may run concurrently with different settings. Serialize jobs
within each environment, not globally across the two hosts. Native Cargo keeps
its canonical target and lock; Modal sync/submission uses
`/private/tmp/brassclaw-modal-build.lock` on this Mac and an immutable source
snapshot with its separate remote cache. Both settings and limits are documented
in [the build environment contract](build-environments.md). This supersedes the
former global-Cargo serialization rule and one-off parallel-host flag requirement.
It does not change source custody. The current Modal policy below owns paid-work
authorization and supported remote-test execution.

The leading chat owns local Cargo, tests, build-artifact cleanup and authorized
remote submissions through the existing Modal controller.
The former [development build queue](development-build-queue.md) is a historical
record, not an active submission or scheduling mechanism. Preserve earlier
receipts and unresolved work; queue retirement does not mark that work complete.

Before implementation, identify the existing subsystem/plan owner, affected
paths, reused interfaces and proposed shared-contract changes. Check overlap
and implement shared responsibilities once. Component review/activation
requirements remain independent of development review.

Record intended behavior, actual source changes, affected packages/features,
required checks and applicable prior evidence in the existing work/validation
record. The leading chat reviews and corrects the connected changes before
rerunning failures. Existing package handoffs remain evidence and identify exact
commits, reused owners, changed contracts, actual receipts, unexecuted tests and
known limitations; they do not require renewed delegation.

Collect coherent, reviewed changes before starting the next compilation.
Compile shared affected artifacts once, then reuse them for the necessary selected
cases. Do not start a new compile for each small patch or repeat passing checks
whose inputs remain applicable. Keep independent failures attributable; a bundle
does not turn unrelated changes into one acceptance claim.

Run long local validation batches through the Screen scripts under the current
global Screen contract above. The leading chat continues independent review and
other authorized work while preserving the batch's frozen inputs. Check progress
at the required safe intervals and on failure or completion; do not busy-poll an
unchanged build. Capture only the actual compiler, embedded-content and runtime
inputs required by the batch, allowing unrelated source work to continue. Changes to those captured inputs
remain private patches until that batch ends. Screen detaches the process; it does
not make competing Cargo executions within one environment or edits to its
captured inputs safe. The isolated Modal environment may compile concurrently.

While a native batch runs, its complete captured dependency/input set is frozen. The
leading chat may inspect source and review independent packages. Integration changes
to captured inputs wait until the batch is terminal or remain unapplied patches.
Do not build another local tree/target or overwrite newer source with archived
bytes. Reconcile actual processes, locks and retained inputs before taking over
work left by an earlier chat; never force-release an active build's ownership.
Release the source freeze after the batch is terminal.
For a Modal batch, the admitted remote snapshot stays frozen; later local
checkout edits cannot change it. A simultaneous native batch retains its own
input freeze independently. Source capture/admission itself still requires
stable local bytes and fails if they change during synchronization.

On this host, Codex configuration supplies `CARGO_TARGET_DIR`. Invoke Cargo directly,
for example `cargo test -p package_name test_name`, without an inline target assignment
or an explicit `/bin/zsh -lc` wrapper. Background runners inherit that configured
environment rather than overriding the target themselves. The one-target,
per-environment serial-execution and disk-space rules still apply.
Do not clean build caches routinely; clean only when required by the disk-space
rules or a diagnosed stale/corrupt artifact problem. Other hosts use their
configured canonical target rather than copying this host's absolute path.

Keep immutable historical source/binary/receipt archives for evidence reuse and
failure diagnosis. They are not competing development trees or build inputs.
Preserve actual needed executables before cleaning disposable caches; do not
clean the repository's entire `target` directory because it contains evidence.
Follow the unchanged free-space rules and choose checks for the merged claim.
A combined-root build does not retrospectively broaden older frozen receipts.

### Modal usage and cost policy (updated 2026-11-12)

**Current user authorization — 2026-11-12:** Modal may be used for necessary
test-program compilation, test execution and other development work whenever
distributing the work credibly reduces total completion time. Local and remote
processes may overlap or run serially. This supersedes the former 60-second
eligibility floor, local-only test rule and previous per-batch Local/Modal question
and in older package instructions. Do not ask again within this scope. Compare
complete turnaround, including source transfer, provisioning, cache state and
result collection; avoid duplicate builds and speculative paid timing runs.
Permission does not establish technical support, image activation or acceptance.

**Activation prerequisite — user instruction, 2026-11-03:** until a suitable
Modal compiler image has been successfully qualified and explicitly activated
for the requested build target, run Cargo locally without asking Local or Modal,
including commands expected to take at least 60 seconds. Authentication,
available storage, a local image definition or a successful image build alone
does not establish activation. Missing, disabled or inapplicable activation keeps
the local path available without a Modal prompt, source upload or cloud-readiness
probe. An explicitly commissioned image setup/qualification job may run under
its own authorization before activation; it does not enable general offloading.

Local execution remains available. Choose Modal only when necessary work has a
credible end-to-end advantage; eligibility is not an instruction to offload
every long run.
Use recent applicable timings for the same packages, features and warm/cold cache
state. If there is no credible estimate, keep the work local and use its normal
required run to inform future estimates; do not launch duplicate timing probes.
Decide before launch; elapsed local runtime is not a reason to duplicate the
same command remotely. Source byte size is not a reliable timing threshold.
The existing controller requires an explicit Modal choice (`--confirmed-modal`),
but no technical 60-second eligibility minimum. An optional
`--estimated-local-secs` must be finite and nonnegative; this input validation
does not replace the turnaround assessment above. Never invent an estimate or
bypass a validator. The existing shared entry point,
[`scripts/local_build.py`](../scripts/local_build.py), selects `--host local|modal`;
the default local path needs no Modal import, source sync or cloud probe.
See [the build integration plan](../combined-building_v3_at_bob3.md) for its
implementation and qualification boundaries. The separate global Screen rule
still applies to builds/checks expected to exceed 60 seconds.

**No speculative spending — user instruction, 2026-11-03:** do not provision
workers, build/publish compiler images or run paid sizing/benchmark jobs merely
to prepare for possible future builds or answer a question. Reuse existing
storage/images. Any necessary paid setup must be disclosed with its estimated
cost as part of a concrete required job, or obtain an
explicit request for image setup and qualification; wait for that authorization
before starting it. Do not solicit a general build-location choice while the
image is inactive. Account authentication and a prepared local script
are not spending authorization. Source sync runs for an actual compilation or
explicitly requested storage setup, not every edit or planning response.

Before an authorized remote compilation, the Modal controller synchronizes exact
source through the existing `modal_source_sync.py` implementation. Standalone
`python scripts/modal_source_sync.py` remains available for authorized storage
setup/sync and uses the same remote lock. Local
Cargo does not require a Modal source sync or availability check. Initial
authorized setup uses `--create`; use the **`brassclaw` Modal environment**
explicitly (the helper's `--environment` default). The default Volume is
`brassclaw-build`, configurable with `--volume` or `BRASSCLAW_MODAL_VOLUME`.
Do not inherit the account's active `main` environment. This is storage transfer
only; it starts no worker and executes no Cargo/test command. The helper uses
the independent Modal lock and publishes a verified `/source/base.tar.gz` and base
manifest once, then only changed-file overlays in `/source/repository.tar.gz`
and the complete `/source/manifest.json`, retaining `/cache` separately. The archives
includes tracked and non-ignored pending files, safe symlinks and executable
modes. A fresh extraction represents deletions without stale working files.
No local `target/` or Git-ignored credentials are synchronized.

Remote compilation requires successful sync/readback, unchanged captured inputs,
base/overlay digest/member verification and fresh materialization before the
direct Cargo command. Apply exact deletions/replacements from the current
manifest and verify every final path, byte hash, symlink and executable mode;
never compile the overlay alone or leave stale base entries in the source tree.
Retain the original HEAD/manifest with results; never compile an old
remote archive after a failed sync. If Modal is unavailable, report that state
and continue an authorized local build; do not hide the sync failure or start a
replacement paid worker. The controller holds the Modal lock continuously across
unsettled-job preflight, in-process sync, readback, submission and terminal receipt
collection. Do not invoke the standalone sync CLI inside a lock-owning controller.
Recheck the captured source identity before submission. A disconnected unresolved
job blocks remote sync/new submissions even after its OS lock is released.

**Remote test support must be real.** The user authorization includes tests and
their compilation. The current controller/worker source supports Apple CLI
product builds and a separate restricted test-build mode: `cargo test --locked
--no-run --lib -p brassclaw_reborn_composition --target aarch64-apple-darwin`,
using the test profile and the validator's supported options. The existing
`run --native-test` / `accept-native --test` paths execute selected collected
Apple test programs locally; they do not run those programs on the remote Linux
compiler host. Source support is not worker/image qualification or activation:
the exact worker/image must support the requested mode, and normal test-mode
use needs its independently qualified activation. An old product-only image or
activation cannot authorize the test mode. Explicitly commissioned qualification
retains its separate authorization under the prerequisite above. Linux test
compilation/execution and other test targets/harnesses remain unsupported by this
command path; extend and qualify the existing owners before using them.
An arm64 Mach-O executable runs on the compatible Mac, not the Linux compiler
host. A Linux test needs its actual libraries, fixtures, services and runtime
paths on Linux. Preserve compile-time paths, companion workers, exact feature/
profile selection and native resource locks. Mocked transport tests establish
controller behavior only. The leading chat retains final acceptance and integration
responsibility; remote execution does not authorize delegation or broader claims.

Clippy, short checks, scripts and tests follow the same demonstrated turnaround
rule. Formatting or metadata normally remain local because transfer has no
advantage. Do not pad batches, duplicate a passing check or build the same
usable target twice merely to collect another receipt.

For an eligible job, record the source identity, exact command/target/features,
timing basis, selected CPU/RAM and estimated compute cost in the existing
validation record; capture actual duration/cost when available with its outcome.
Request only resources justified by the workload and measured scaling, preserve reusable
toolchain/dependency caches, and release paid workers after their necessary work.
No GPU is needed for ordinary Rust compilation. Required checks are never omitted
or weakened to meet the time/cost policy.

The leading chat controls Modal submissions directly under the independent remote
lock until remote Cargo is confirmed terminal. Native Cargo may run concurrently
under its native lock with different settings and a separate target cache.
A disconnected client is not proof that the remote job stopped; reconcile its
actual state before admitting another remote build or changing remote source.
Local work remains available when remote state is unresolved.

**Local tests may run concurrently with remote work.** Native test compilation
uses the native Cargo lock and its canonical target; execution-only native
runners retain their existing backend/test-resource locks. Preserve exact
application/worker/test artifacts, fixtures and source inputs for each claim.
Do not interrupt or bypass an active native build's locks/frozen inputs to enable
concurrency. The remote worker uses its already captured immutable snapshot;
local results establish only the source/artifacts actually tested, even if Modal
is compiling a different snapshot. Supported remote tests retain their own
equivalent fixture/backend locks and exact execution receipts.

The local checkout remains authoritative. Remote jobs use an exact isolated
source snapshot with original tracked/pending input hashes, not a second editable
development tree or an old projection restored over the checkout. A persistent
remote source directory may receive one-way changed-file updates between jobs,
including deletions, after its prior job is confirmed terminal. Verify the full
resulting input manifest before compiling; do not sync into a running job's
inputs or overwrite local changes from the remote directory. Preserve a separate
remote target cache with platform/toolchain/profile-aware identity; do not sync
local and remote `target/` directories or mix Linux artifacts into the local
macOS target. Persistent storage and transfer allowances are distinct from
compute cost and must use actual current account pricing, not an assumption that
all storage/transfer is free. Return logs and exact source/
artifact identities through existing evidence owners. Remote Linux compilation
or lint does not establish macOS/Windows acceptance or local test completion.
Do not copy operator/provider credentials into the source snapshot. This policy
does not authorize provisioning or compiling as part of a documentation edit.

**Evidence retention format (2026-11-02; applicability clarified):** compiled
validation batches retain `source.json` (source manifest plus HEAD commit hash),
applicable `applied.json` records with before/after identities for changed inputs,
the actual runner, per-step logs,
`completed.json` and the compiled test binaries used by the claim. Existing
`original-runner.py` records retain their meaning; do not invent a Python runner
for a check executed through another supported path. `accepted.json` is written
by a separate post-run acceptance step, not inferred from command completion.

The source manifest must cover the actual selected source inputs, including
relevant non-ignored pending files, not just tracked files and HEAD. Retain
per-file SHA-256 hashes and applicable file kinds, symlink targets and executable
modes. Represent added and removed inputs through the applicable existing
manifest/change records. Reuse or reference controller-owned manifests and
receipts instead of duplicating them or introducing a new evidence format.
Record relevant external fixture, configuration, toolchain and artifact identities
through their existing evidence owners; do not copy secrets or collect arbitrary
ignored files into a source manifest. Historical receipts retain their original
scope and formats; reassess applicability rather than rewriting their bytes.

Script checks retain their actual execution evidence, not nonexistent compiled
test binaries. Ordinary documentation-only checks keep the lightweight exception
in "Reuse evidence and stop" below. The runner must not copy the full working
tree, `crates/`, `docs/`,
root plan files, or changed-file copies (`owned-source/`) into
`target/validation/`. Binary SHA-256 hashes in `accepted.json` are the
immutable artifact identity; the binary is retained for re-execution
capability for the accepted run only. Binaries from failed and superseded
intermediate runs are disposable after the receipt is written.

## Reason before compiling

Use the development LLM's reasoning capability to diagnose, design and review
the change. BrassClaw's runtime Tier-0/LLM-minimal rules govern product
execution, not the reasoning used to develop it.

Before editing, establish the expected behavior, the cause of any reported problem,
affected callers and contracts, and any unresolved assumptions. For a capability,
first search for existing Recipes, variants, Skills, PythonCode and ToolSkills.
Justify a new Rust Tool with the exact missing system primitive after considering
an explicit sequence of existing usages. Rust infrastructure work may be needed
for runner, binding, persistence, lifecycle or kernel support. Repair those gaps
in their owning layers; they do not justify hiding a user workflow in a new Tool.
Limit exploration to the affected behavior, shared contracts and necessary
consumers. Reuse source knowledge already obtained in this session while it
remains current; reread when relevant edits or unresolved questions require it.
Do not repeatedly inventory the whole repository for each small edit. Still search
for other affected instances when diagnosing a shared defect or changing a shared
contract; bounded exploration must not leave known consumers unfixed.

Before changing an interface, read its actual definition, the implementation
selected by the relevant feature configuration, and the affected callers.
Trace data, errors, ownership, wrappers, persistence and side effects through
the affected path. Find all implementations when changing a trait. Do not infer
APIs, fields or behavior from similar names or memory, or use compiler failures
to discover interfaces already available in source. Resolve relevant assumptions
through source inspection before relying on them. When inspection cannot resolve
a concrete uncertainty, run a small targeted experiment and state what it will
establish; this may require compilation before the work package is complete.

Before making the change, reason through the exact argument and return types,
ownership and borrow lifetimes, mutability, async/Send requirements, imports and
visibility, feature-gated code and every affected trait implementation. Check
the intended edits against neighboring working code and the actual dependency
APIs. Address predictable type, ownership and visibility problems in the planned edit.
Reasoning reduces avoidable failures; it does not replace the real compiler when
changed Rust requires verification.

## Implement and validate coherent work packages

This sequence adds no requirement for a separate planning document, approval or
subagent; existing authorization and component approval requirements still apply.
Scale the analysis to the change; a small fix needs only a brief review.

1. **Define one bounded behavior change.** Identify the expected result, affected
   contracts and callers, existing applicable evidence, and the required checks
   from the table below and subsystem acceptance criteria. Include the producer,
   data handoffs and consumers needed to make this change complete. Split unrelated
   changes into separate packages; do not batch an entire plan before testing.
2. **Complete the connected implementation.** Update the affected contracts,
   implementations and callers together, including necessary regression coverage.
   Avoid compiling after each small edit. Compile earlier when a concrete unresolved
   question blocks further work or when a shared boundary needs an intermediate
   check before dependent changes would make failures difficult to isolate.
3. **Review the complete relevant diff before validation.** Check argument/result
   types, ownership, feature configurations and affected callers. Trace normal,
   missing, empty, invalid and interrupted cases where applicable. Check error
   propagation, retained revisions, cancellation and completed or unresolved effects
   when affected. Confirm the intended production caller reaches the change.
   Correct source-visible defects together and identify remaining questions that
   require execution. A mental walkthrough is not observed behavioral evidence.
4. **Run the smallest sufficient validation batch.** Cover the required behavior,
   remaining uncertainties and affected-package linting where required. An existing
   caller-level test may cover several properties; add separate tests only for
   important cases it does not reliably exercise. Do not routinely stack check,
   build, test, all-feature lint and release build. A test build can supply the
   compilation evidence for its actual targets/features; build another binary only
   when that artifact or a different configuration is required. A batch may need
   several commands and must not omit required acceptance cases to save time.
5. **Repair causes before rerunning.** Read the complete available diagnostics,
   trace the causes and fix the connected set of defects before the next expensive
   run. Review the corrections, then repeat failed checks and any previously passed
   checks whose applicability those corrections invalidate. If the same failure
   recurs, revisit the diagnosis before another rerun; do not repeat an unchanged
   command without a specific reason, such as a resolved environment failure or
   an explicit investigation of nondeterminism. Do not start a new
   compilation for every individual diagnostic fix.

For checks that compile/link code, run native workers or external services, or
exercise a broad suite, identify the requirement or unresolved
question it covers and why existing evidence is insufficient. Keep this rationale
brief in the validation record or progress update; do not create a new reporting
framework. Stop validation for that package after its required applicable checks
pass, then continue other authorized implementation work. Broader combined-product
and release acceptance still runs at its required integration/cutover milestones;
a local work package is not a substitute for those gates.

## Choose evidence by the claim

Apply every row relevant to the change. One check may satisfy several rows;
overlapping requirements do not require duplicate executions. The table defines
development evidence and does not replace component review or release gates.

| Change | Required validation evidence |
| --- | --- |
| Ordinary documentation or development policy | Inspect the diff, check relevant links and consistency, and run `git diff --check`. No Cargo execution solely for prose. |
| Component data, prompts or PythonCode | Check affected schemas, references, routing, associations and behavior through the relevant execution path. Stored drafts and development tests do not establish activation. Before activation, changed authored components require own A function Q1/behavior/human Q2, with Skill/code reviewed as one functional subject. Verified S uses controlled noncircular development review, integrity/Q1/behavior, independently qualified prerequisites and applicable exact usage evidence, outside the normal authored Q1 queue and without additional installed or external-maintainer human Q2. New/changed Recipes validate supported workflows/variants using approved constituents without reapproving unchanged components. Existing exact authored profiles retain their supported scope until connected successor cutover. |
| Seeder source or embedded runtime content | Validate the affected seed/integrity and execution contracts. These changes can require recompilation even without a new Rust function. |
| Rust behavior | A focused regression or existing behavioral test through the relevant caller, plus affected-package linting with the relevant feature configuration. |
| Database semantics, migrations, security or runtime lifecycle | Focused real integration/production-path acceptance, including relevant failure cases. Source reasoning alone cannot certify these claims. |
| Shared contracts, dependency edges, build configuration or release | Expand to affected consumers, architecture checks and the applicable acceptance matrix. Release builds belong to release/performance work. |
| Validation scripts, hooks or CI | Review the actual execution path and use relevant real checks. Do not add a second validation framework just to reduce compilation frequency. |

Use real implementations and verify real results. Do not introduce fake commands,
mocks, stubs or simulated success to avoid required verification. Caller-level
coverage of a PostgreSQL path needs actual PostgreSQL; use the actual backend
for filesystem or other backend-specific claims. Pure logic can be tested
directly without adding substitute services. Add focused regression coverage at
the layer that catches the bug; one test may cover several cases, while distinct
failure modes may require more. Do not duplicate helper tests merely to increase
test counts. Existing coverage may suffice when it already exercises the
regression; explain that evidence. Honor documented subsystem acceptance.
Verify that the intended tests actually ran: a zero exit code with zero selected
tests, skipped database tests or unavailable dependencies does not establish the
behavior. Record those gaps as unverified, not passed. Do not remove a required
case merely because its environment is unavailable.

For dispatch, retry, cancellation, continuation or recovery changes, apply
skills.md's exact failure contract and tools.md's durable effect/recovery contract.
Only genuine No-Match enters Tier 2 initially. Active-selection failures,
ambiguity, matching/DB/composition errors and begun Recipe failures remain
distinct and must receive a successful repair-queue acknowledgement before their
associated user query is declared No-Match and handed to Tier 2. Reconcile an
unknown acknowledgement against the original handoff; do not manufacture
success or a user query for private work. Follow
[the component handoff contract](../recipe.md#repair-queue-handoff-for-ordinary-user-queries-operator-override).
Preserve invocation counts, original deduplication keys
and arguments, pinned selections and confirmed/unresolved effect status across
waits, reclaim and recovery. Required dispatch intent/count persistence precedes
effects. A timeout or missing completion record does not prove no effect occurred.
Retries need explicit eligible outcomes and trusted safety evidence; recheck live
policy, cancellation and attempt freshness before dispatch. Never replay completed
effects because output validation, a later step or reply persistence failed.
Fatal VM recovery must fence the old generation and reconcile recorded effects
before supervised replacement; no whole-Recipe replay or per-chat/Tier-2 fallback.

Fix warnings introduced by the change, including those surfaced in unchanged
consumers. Report unrelated baseline warnings separately; do not suppress them
or expand the task to clean up the workspace. Strict full-matrix CI/release
checks remain authoritative. If baseline warnings block a strict check, report
the limitation instead of claiming success.

## Reuse evidence and stop

Capture command output once. Record the claim established, tested commit or
relevant diff, actual caller/test target and Cargo manifest path, package,
features, toolchain/profile, result and limitations. Where relevant, identify
component revisions/checksums, association approval records, retained implementation
artifacts, database migration state, catalogue generation and effective settings
revision. Separate test workspaces need their own applicable evidence; a root
workspace result does not cover them automatically.
Record shared environment and source details once per batch and reference them
from individual results. Reuse existing logs and receipts rather than creating
parallel evidence formats or copying full outputs into multiple documents.
For ordinary documentation-only changes, review the diff, relevant links and
consistency and record the whitespace result; no runtime manifest or new evidence
archive is required. Embedded runtime documents follow the seed/content row above.

Passing evidence remains usable until a relevant code, dependency, runtime data,
artifact, configuration or toolchain change invalidates its applicability. A newer
prose edit does not invalidate unrelated runtime evidence. If a binding contract
or acceptance claim changes, preserve the historical result but reassess whether
it establishes the new requirement. Do not rerun a command to retrieve output,
satisfy another checklist containing the same command, or produce a second
success message.

Keep target directory, feature set and build profile stable during a validation
batch. Coordinate work so checks cover a stable relevant diff; do not certify
concurrent edits made after the check. Queue Cargo work sharing a target directory
rather than starting competing builds. A Cargo lock serializes builds, not source
edits. Coordinate with other writers so relevant compiler inputs stay unchanged
during validation; if they change, identify which results must be repeated.
Unrelated edits do not automatically invalidate the entire batch.

Historical snapshot-replay procedures do not authorize restoring an old snapshot
over the shared checkout or reviving a retired build mirror. If files in the
canonical checkout were restored with preserved timestamps, Cargo may reuse stale
artifacts. In that case, finish any active build, verify the intended current
contents (including removed inputs), and invalidate affected build fingerprints
or give restored inputs fresh modification times before rebuilding. Hash equality
alone does not prove that an executable was rebuilt. Preserve any earlier result
with its limitation; do not clean unrelated caches to address a localized problem.

Finish a work package when the change is reviewed and its required relevant
checks pass. Continue remaining authorized work; finish the overall task only
when its requested implementation and acceptance are complete. Broaden or repeat
checks only for new changes, failures, acceptance requirements or a
remaining uncertainty. Report skipped, blocked and unverified checks honestly.
Identify whether evidence covers a helper, constrained draft-validation path,
candidate integration or ordinary production caller. A prerequisite change can
be complete while activation, production wiring or the v3 cutover remains open.
Passing real worker/database tests on a candidate path does not certify ordinary
startup or whole-task completion. Production/cutover claims require the applicable
Phase 0a, Phase 3a and Phase 7 acceptance and Phase 8 cutover gates in
simplified_v3.md through the actual supported product path.

## Iteration, submission and acceptance

During iteration, use source reasoning and the smallest relevant checks. Before
submission, format/review the final diff and reuse passing targeted evidence.
Existing hooks, CI and release acceptance checks remain in place. Do not repeat
their entire command lists during every intermediate edit. Expand local validation
when affected contracts, failures or acceptance requirements justify it, and keep
real production-path coverage for database, runtime and security changes.

Development-only policy lives in this unembedded file and `.claude/rules/`.
The architecture guides and executable component seeds remain embedded and
integrity checked. Keep frequently revised development procedures here; do not
remove runtime seed verification to avoid compilation. Component data changes
applied through supported stores can avoid a binary rebuild; edits to Rust seed
constants cannot. Externalizing executable seed data is a separate architecture
change requiring its own integrity and upgrade contract.
