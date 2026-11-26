> **Current scope / source correction — 2026-11-26 (F92):** Current protocol inventory: global worker protocol 21; utility protocol 5; dump ABI 0xBC05. These are distinct contracts. Historical mismatch/control-protocol tests retain their original version numbers and scope. Install and validate application/worker as an exact pair; a documentation number does not confer cross-version compatibility. See [implementation-status.md](../implementation-status.md) for current scope.

> **Current scope / source correction — 2026-11-26 (F79):** Superseded startup qualification requirement: exact canonical shipped definitions inherit provisioning validation during installation, first start, restart and upgrade; do not rerun component Q1, behavioral fixtures or installed human Q2. Qualify before shipping. Integrity, persistence, supported binding/loading, migrations and live kernel policy remain technical checks. Authored changes and their supported review-queue recovery retain their own approval requirements; historical E01 results remain unchanged. See [implementation-status.md](../implementation-status.md) for current scope.

# Recipe-owned source compiler

> **Current status — 2026-10-22:** use [the combined implementation and ownership
> index](../implementation-status.md) for implemented boundaries, applicable validation and remaining
> work. Earlier dated source observations below are historical where superseded;
> binding contracts remain in force. Implement each shared responsibility in its
> named owning plan, then reuse it here. A source-only/closed check is not public
> activation, deployed support or full-v3 completion.


The installer retains exact component drafts, then qualifies the packaged
source-only workflow through its closed `system_seed` owner. It currently produces
quarantined base-prompt, Prefix-Maker and Sempai source-only packages. Sempai uses
the declared release inventory and the explicit context-aware v5 layout. It does
not reuse the older standalone Sempai compiler's transport or persona. The qualified program is private:
it returns a durable receipt and is not advertised as an ordinary chat Recipe.
Generate jobs, accepted model designs, target tokenization, activation and cache
warming remain separate work; qualification alone does not enable their WebUI actions.

`brassclaw_skills::prefix_compiler_components` supplies reusable PythonCode for
whole-source segmentation, compilation stages and receipt formatting. It reuses
`prefix_reference_components` for rendering, `utf8_digest_components` for one JSON
Tool usage, and `prefix_generation_components` for immutable retention. The
source compilation Recipe orders those components; Rust performs hashing,
storage, transport, integrity and kernel checks.

## Source-only output versus finished target prefix

This document describes the retained source-only workflow, not finished serving.
The [shared prefix contract](model-token-limits.md#prefix-selection-pair-design-and-assembly--binding-target-2026-10-26)
requires generation-time formatting of the selected profile for a provider/model
pair, using the same accepted pair design as Kohai/Sempai. Profile content rules
remain separate. Base is the default only without a specific Recipe/Orchestrator/
role selection; composites require an explicit content contract. Kohai first
formats only the dynamic Orchestrator prompt for its target pair. A connected/
enabled Sempai corrects that formatted prompt using its own generated reviewer
prefix/design and returns the final dynamic prompt. Kohai then inserts the intended
finished prefix unchanged exactly once before it, without formatting it again,
before final checking/send. Current source-only output supplies
neither that serving artifact nor qualification of the actual request mapping.
The finished-generation consumer must satisfy the
[explicit handoff acceptance](model-token-limits.md#explicit-handoff-between-the-two-model-requests),
including the returned final dynamic value and the same accepted design revision
for generator, Kohai and Sempai when using the same provider/model pair.
Canonical mutable limits stay with the provider owner and all editors link there.
No provider host/config/template installation is part of compilation.

Finished target generation requires the saved pair design's
[concrete construction rules](model-token-limits.md#formatting-design-must-contain-construction-instructions)
from provider facts and model/template/cache research. The source-only segmentation
and rendering below are not a substitute. Consumer qualification must show the
compiler actually uses the accepted instructions and Kohai uses their dynamic
prompt/join counterpart, with exact cases and preserved artifact bytes. Research
is separate preparation; deterministic Generate cannot browse or synthesize a new
format on demand. Cache facts constrain supported layout, not the server allocator.

## Input and provenance

The `brassclaw-prefix-source-snapshot/1` input contains `profile`, `release`,
`header`, `evidence_view`, complete `sources` and three original `procedures`.
Each source declares its canonical relative path, kind, disposition, reason and
complete UTF-8 text. The seven component/architecture guides are mandatory;
Prefix-Maker additionally requires its dedicated reference. Sempai requires its
complete selected authoring/compatibility guides and upstream model-reference
corpus; complete originals remain archived separately from presentation. Component-library
coverage is not implied by including those guides.

The owner must build that snapshot from its retained source/design/code selection.
Caller-supplied procedure text does not prove which compiler ran. Keep the complete
retained graph and original procedures with the task; do not look up latest during
execution. The compiler preserves originals by content hash, full evidence cards,
source inventory, rendering/range data, procedure files and immutable manifest.
Literal v1, exact-unit-deduplicated v2, v3 with trailing inventory and v4 with
progressive stable sharing are
versioned options; none silently summarizes or clips originals. V3 uses the same
evidence identities and unit map as v2, moving disposition/reason metadata after
the complete reference cards. Inventory-only changes preserve the reference text
before that backmatter. Content changes or changed shared-unit grouping can still
invalidate earlier tokens; measure actual model/template token sequences separately.
V4 always leaves the first occurrence literal and references it from later exact
duplicates, so appending a later duplicate does not relabel earlier references.
Source insertions earlier in canonical order and content edits can still change
earlier tokens. Every format retains the same complete original/range map.
V5 adds conservative source-family context captions and shares a complete unit
only inside the same declared context. Equal SDK/reference/component bytes can
therefore remain separate. Its `brassclaw-prefix-render-map/2` identifies each
(context, unit hash) group and its exact originals; compiler design `/2` records
complete included-source context assignments. Captions are compiler metadata,
not quotations or proof of API availability, compatibility, approval or permission.
Storage verifies map/assignment integrity; qualified Python owns classification.
Existing defaults and accepted designs are unchanged.

## Execution

1. Validate the canonical positive decimal profile revision.
2. Prepare complete sources and the first ordered hash batch in PythonCode.
3. Hash through `digest_utf8_texts`, then prepare references in PythonCode.
4. Hash evidence identities, then render in PythonCode.
5. Hash all artifacts, then prepare the generation identity in PythonCode.
6. Hash the identity, then finalize the package in PythonCode.
7. Retain once through the existing immutable-generation usage.
8. Format the actual quarantined retention result as the internal task receipt.

Every hash and retention dispatch has its own ToolSkill/executable pair. Pure
stages have no artificial Tool binding. Runtime values remain typed data; the
compiler does not execute source references or turn them into Python programs.
Loading the library performs no usage. Hashes use exact UTF-8 bytes without
Unicode or newline normalization. One hash batch permits at most 8192 strings;
exceeding that technical bound fails the build. A qualified batching workflow is
required before claiming larger complete-library coverage; removing sources to
fit the bound is not supported.

The final string is `prefix-generation:<profile>:<retained package SHA-256>`.
It is neither approval nor proof of task completion. The admission owner must
verify the actual correlated immutable row, dispatch/effect records, cancellation
and settlement before reporting completion. A lost result never authorizes replay
of Retain or of the whole Recipe. Source-only manifests remain unmeasured,
activation-ineligible and cache-unverified.

## Development checks

From the repository root on Linux or macOS:

```sh
python3 -m unittest discover -s scripts/prefix -p test_prefix_compile_logic.py -v
```

This checks the supported source profiles and render formats against complete current guides
and independent SHA-256/original-byte assertions. It is CPython evidence only.
Native tests additionally inspect and run the same packaged definitions in Monty,
prepare the exact retained Recipe graph, and exercise registered hashing/retention
with PostgreSQL, duplicate retention, missing-source rejection and live policy
blocks. Those development tests create no approval or active catalogue entry.
Installation qualification must use the existing closed bootstrap owner and actual
durable receipts before production admission is enabled.

## Archive references and input evidence

New output inventories use `brassclaw-prefix-generation-sources/1`. Their
`artifact` fields resolve directly to the retained `raw/<SHA-256>` originals.
`input_artifact` points to `source_snapshot.json` for the Monty stages or
`input_sources.json` for the offline compiler. The former preserves the exact
canonical task snapshot; the latter preserves the exact original input manifest,
including its original formatting and input-package object names. Profile design
metadata is retained for literal v1 builds too.

Historical `brassclaw-prefix-source-package/1` output inventories remain readable;
their `artifact` fields belong to the input package namespace. Resolve their
archived originals by the established raw-by-hash layout rather than interpreting
those old fields as generation file paths. Immutable historical artifacts are not
rewritten. The importer checks new archive/input relationships, citation identities,
full ranges and counts independently of the generic package hashes. None of these
integrity checks qualify knowledge or execution.

## Internal Recipe completion

Compiler work produces a durable receipt instead of a chat reply. The task owner
selects one exact inspected program and typed input snapshot. The global Python
root reads that selection and runs its prepared Recipe flow; the Rust adapter
executes only the requested step. An internal task cannot resolve chat intents,
select an additional named Recipe, publish a reply or invoke unrelated root ports.
Its receipt must be checked against actual native answers and durable generation
bytes before completion is accepted. A nonempty string alone is insufficient.

The development observer uses that same Python flow in a bounded contained
worker and closes its private claim after shutdown/reaping. It retains observations
without granting bootstrap approval or exposing a production worker service.
Negative checks distinguish an intended contained Python rejection from transport,
resource or process failure. Native invocation records must cover the whole run,
match the selected Recipe/binding and observed argument/answer fingerprints, and
retain their actual attempt counts. Production Generate admission still depends
on closed installation qualification and durable job integration.


## Closed installation qualification

`bootstrap_compiler_approval` verifies the exact packaged dependency graph, actual
native implementations, captured Monty worker and inspection/validation sources.
It reuses the existing canonical Retain approval. Its Q1 intent commits before
behavioral effects. Eight fixed cases run through the global Python Recipe flow;
the owner rereads their admitted selections, invocation arguments/answers/attempts,
independent UTF-8 digests, complete originals, literal/deduplicated views and
immutable receipts before committing behavior and hash-usage approval together.

Completed proof reuse performs no new dispatch. An incomplete intent requires
reconciliation and cannot replay the cases. Operator Tool blocks remain effective.
Synthetic fixture artifacts carry a qualification namespace to avoid upgrade
collisions with earlier profile revisions. That namespace affects validation
metadata; it is not a production prefix design setting. CRLF YAML and embedded
model control tokens remain exact in archived originals and safely literal in the
rendered view. Model/cache quality stays unqualified.

Native acceptance is recorded in
`target/validation/prefix-registry-artifacts-p6m1aifn/accepted.json`. It includes
private association pinning and public-route denial, immutable-record-safe intent
rejection, repeated coherent proof readback, source/archive checks, large-value
storage and all four domain compiler regressions. It applies to that frozen source.

## Durable snapshot jobs

`RebornRuntime::submit_prefix_generation_snapshot` is a low-level source-only
submission boundary. Its actual runtime/PG integration passes in
`target/validation/prefix-registry-artifacts-c5z_1d40/accepted.json`, together with
strict linting, result contracts and standalone consumer regressions. It retains the first canonical
snapshot, profile revision, compiler selection and data scopes under the existing
run UUID, then submits through ordinary durable turn admission. A reconnect reads
that definition; it does not replace sources or start another task executor.
The host resolves only an exact qualified compiler selection. Python owns the
Recipe stages; current kernel policy and native effect journaling still apply.
The final internal receipt must match actual immutable output and original inputs
before ResultOnly settlement. No assistant reply is fabricated.

This boundary is not the WebUI Generate action, an authoritative source collector,
a complete-library coverage claim, an accepted model design or activation. The
remaining profiles and normal Generate UI stay gated until their complete source,
target and approval paths pass. Unknown or incompatible retained compiler revisions
fail closed pending recovery; they never silently use the newest revision.

## Installed core references

Database-backed capture passes the native/strict-standalone freeze in
`target/validation/prefix-registry-artifacts-lbw2_5kw/accepted.json`. Packaged core
references and their declarative framing are retained as immutable class-17
revisions through the existing component store. Exact package verification is
separate from editable `reborn_docus` compatibility projections. Reseeding leaves
those projections and newer authored revisions untouched.

`submit_current_core_prefix_snapshot` captures those exact release references and
the existing coherent ordinary-workflow/root catalogue export, then uses the same
submission/compiler path. Both provenance envelopes remain archived. It requires
no developer checkout or network discovery. Its header explicitly identifies
missing private workflows and other documentation; it is not the normal complete
Generate action, a model-specific design or activation. Profile framing comes from
`core-reference-designs.json`, as data, and does not select new executable code.

## Job inspection

The read-only `GET /api/webchat/v2/prefixes/{name}/jobs/{job}` integration passes in
`target/validation/prefix-registry-artifacts-oboa7t42/accepted.json`. It projects existing immutable job references, actual turn/admission
status and native operation counts through the normal authenticated facade. It
returns completed result references only after verified durable settlement and
turn completion. A captured definition without a run remains explicitly unadmitted.
Inspection performs no admission, recovery, completion or retry and does not load
the large compiler/source bodies for each poll.

## Contained offline model encoding

The fixed `brassclaw_model_encoding` engine is available through the retained
Monty utility worker's `EncodeModel` operation (utility protocol 4). It renders
ordered chat contexts and measures complete unpadded/untruncated token IDs,
returning hashes/counts and common-prefix hashes rather than large token arrays.
JSON uses Python-compatible ordering, spacing, escaping and float round trips.
No template filesystem loader, remote tokenizer code or provider is involved.

Frozen receipt
`target/validation/prefix-registry-artifacts-dvpfuk_0/accepted.json`
covers focused engine tests, the independent offline Hugging Face AutoTokenizer
oracle over retained Ornith originals, and real contained-worker measurement,
invalid-input rejection and deadline handling. The fixture explicitly supplies
1 GiB preparation memory and a 120-second deadline; it does not alter production
defaults. This proves the tested offline encoding path, not universal model
compatibility, server identity, attention/recurrent cache reuse or answer quality.

The native model-artifact adapter and canonical encoding-usage drafts still need
production-native/association acceptance before generation Recipes can select
and use them as an approved dependency. Generation/design acceptance, complete
source capture, model context headroom, cache qualification and activation remain
separate workflow steps.

The effective-template adapter additionally keeps original model-template identity
separate from a supplied template. Candidate templates are bounded rendering data;
measuring them grants no design acceptance. MiniJinja compatibility is explicit:
`vendor/minijinja-compat` supplies eager sequence concatenation, and the environment
makes `None is iterable` false. The source template remains byte-identical. The
four-test/contained-worker receipt is
`target/validation/prefix-registry-artifacts-33w6ysc2/accepted.json`; the independent
12-context full injected-template equality receipt is
`target/validation/prefix-encoding-reproduction-xk42v_67/accepted.json`.
Native DB/Recipe bootstrap and serving/cache acceptance remain separate.

Retained-run prefix lookup now returns a typed error for a missing/expired capture
or scope mismatch. It never substitutes the newest catalogue. The ordinary global
matched/No-Match regression passed in
`target/validation/prefix-registry-artifacts-tvsgm75_/retained-prefix-accepted.json`.
This does not yet implement full model/design/generation restoration after restart.

Observed core capacity is still too large for the historical 131,072-token target:
the real source-only v2 native measurement contained 141,820 framed tokens. The
originals and failed generation remain retained. A successful offline measurement
does not make that artifact eligible for activation or justify clipping mandatory
content or silently changing server settings.


### Corrected native template measurement (2026-10-19)

Frozen receipt `target/validation/prefix-registry-artifacts-pct_i_6f/accepted.json`
passes the real model-artifact API/DB import, registered encoding handler, live
policy failures, exact usage inspection and full independent Hugging Face
comparison for 12 effective-template contexts. The same batch passes strict
affected/standalone lint, three standalone consumer regressions, job routes,
closed compiler fixture and internal result contracts. The source-only v2
reference is 602,078 bytes. Its effective-template requests contain
141,857–142,100 tokens, with 141,840 shared leading tokens. All originals remain
retained; this package cannot fit the historical 131,072-token serving setting
before output/additional-input allowances.

This qualifies the candidate integration only. Canonical encoding usages still
need their closed bootstrap behavior/approval evidence and Recipe execution;
model/design acceptance, serving/cache checks and normal Generate remain open.


<a id="reusable-template-and-capacity-components"></a>

### Historical supplied-template measurement components (diagnostic scope)

`prefix_template.py` is the shared supplied-template diagnostic implementation;
it is not the current production server-template installation contract.
`prefix_evidence.py` re-exports it. Move the complete compiler directory, not a
single script. Procedure snapshots and base-compiler provenance retain the
adapter source with a dynamic hash. Its class-22 export and
`prefix_capacity.py`'s explicit-argument helper pass real Monty preload inspection
and execution in `prefix-registry-artifacts-gg8vy9cz/accepted.json`. That batch
also passes the native model store/handler, 12-context full-reference/HF checks,
capacity negatives, strict lint, standalone consumers and authenticated routes.
The earlier `ej4azlex` and full `v9nwiqdb` native runs failed on a default argument
that the preload loader rejects; they remain failure evidence.

The new measurement Recipe draft composes those pure components with canonical
JSON digest and model-template encoding usages in ten explicit steps. It checks
both original and effective template identity and reports capacity without
truncation. Candidate graph/behavior acceptance, bootstrap qualification and
generation-job integration remain required; it is not an activated Generate
workflow.

The ten-step retained graph/preload check now passes in
`target/validation/prefix-registry-artifacts-9dbqe6sy/accepted.json`, together with
native model-store/encoding and full-reference/HF checks, strict affected and
standalone lint, three standalone consumer regressions, routes and the ordinary
matched/No-Match single-root regression. Full measurement-Recipe execution and
closed usage qualification are separate acceptance requirements.

### Closed encoding usages and complete measurement execution

`target/validation/prefix-registry-artifacts-8_yma761/accepted.json` passes the
installation owner's two exact encoding usages through the actual Recipe/native
dispatcher and immutable journal. Fixed tokenizer fixtures check full token IDs
despite saved truncation/padding, original/supplied templates, determinism, denial,
invalid inputs/assets and rendering fuel exhaustion. Proof re-reading and a
rollback-only incomplete-intent regression establish no replay. Fixture imports
are private unqualified data, never serving selections or approval claims.

The same batch runs all ten measurement steps with the real complete reference
and 12 HF-verified probes. It verifies both native dispatches, exact ordered
report, internal capacity receipt and durable attempt/answer records, without
publishing a reply or writing approval evidence. Standalone consumers, routes
and the ordinary single-root regression pass. This is scoped development
execution; complete production workflow qualification, model/design selection,
native-library memory containment and generation-job integration remain open.

The installed stable measurement graph also passes
`target/validation/prefix-registry-artifacts-zxqty2cv/accepted.json`. It uses the
same canonical digest and template-encoding combinations as their qualified
usages; it does not create duplicate Skills for measurement. Closed whole-workflow
qualification now passes `target/validation/prefix-registry-artifacts-3tx1j8xr/accepted.json`
through the existing selected-variant evidence store. Eight closed cases verify
every actual step and native invocation, including failure after completed calls,
proof corruption and no replay. Full-reference/HF, scoped lint, standalone
consumers, routes and the ordinary single-root regression also pass. This does
not qualify a serving target, model design, native-library RSS bound or answer
quality; normal Generate remains gated.

### Retained model/design measurement jobs

The diagnostic measurement boundary resolves an existing compiler-package
generation, compatible profile design proposal and namespace-bound model artifact
set. It captures the complete reference, original template, exact ordered chat
probes and explicit capacity assumptions once. A configured context limit is
only a ceiling on that diagnostic assumption; an unknown limit is not inferred
from a model name or an imported tokenizer.

The authenticated API is `POST /api/webchat/v2/prefixes/{name}/jobs/{job}`, with a
canonical non-nil caller-chosen UUID. Its request fields are:

```json
{
  "expected_profile_revision": 1,
  "generation": "<retained-generation-sha256>",
  "proposal": "<retained-design-proposal-sha256>",
  "artifact_set": "<retained-model-artifact-set-sha256>",
  "probes_json": "<JSON array of at least two chat probes>",
  "context_window_tokens": 131072,
  "reserved_additional_input_tokens": 2048
}
```

The numbers above are explicit example assumptions, not model-independent
defaults. Output allowance comes from the selected proposal. Each probe has
`{"kind":"chat","context_json":"<exact serialized chat render context>"}`;
text probes are rejected because they bypass the template being measured.
Probe completeness for the actual provider/consumer remains a separate acceptance
requirement. The proposal remains unaccepted and imported model files remain
unverified even when the calculation fits.

The existing GET of the same job URL reports run/admission status, native effect
counts and the internal capacity receipt. Repeating the same POST retains the
same capture and ordinary run; changed inputs under that UUID conflict. Reading
status never retries work. The existing global orchestrator executes the qualified
ten-step Python Recipe; Rust retains data, binds primitives and verifies the
correlated native journal. This operation writes no design acceptance, serving
selection, cache readiness or model-quality verdict. Normal Generate remains
blocked on its remaining prerequisites.

The native database/global-runtime regression passes in
`target/validation/prefix-registry-artifacts-62egl9f8/native-registry-export.log`.
It uses authenticated ingress, the full reference and HF-checked model probes,
verifies both actual native calls and exact report, and proves repeated POSTs do
not replay completed work. The supplied reference does not fit the explicit
131072-token context assumption. The UI adds an Offline measurement panel under
generation history; its retry/filtering/limit-state tests pass separately. The complete scoped batch passes
`target/validation/prefix-registry-artifacts-62egl9f8/accepted.json`, including
affected/standalone lint, standalone consumers, routes and ordinary single-root
behavior. Embedded/browser UI acceptance and current shared-tree integration
remain separate checks.


### Sempai installed source-only adapter

The installed compiler Recipe also accepts `sempai`, requiring the v5 contextual
layout and complete binding/authoring/compatibility guides. Its declared-release
selection includes pinned official Monty model-reference files; core-only capture
is rejected. All original archived sources remain available, while old reviewer
personas and teaching receipts remain outside this model view pending current
contract review. The Prefix-Maker authoring procedure is excluded.

This extends the existing source-only submission/storage/measurement owners. It
does not replace the legacy standalone Sempai compiler or extend the development
build worker. It does not activate a reviewer, accept a model design or establish
model capacity, proposal quality or cache reuse. Source-only output is quarantined.
