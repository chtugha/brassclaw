> **Current scope / source correction — 2026-11-26 (F42):** The current component guides in [AGENTS.md](../../../AGENTS.md) supersede older Skill/Scaffold and approval clauses in this requirements reference. Authored Skill/code receive their own joint functional review with separate immutable identities; unchanged approved prerequisites are reused. Shipped exact definitions carry development/release validation into installation, startup, restart and upgrade without rerunning component Q1, behavioral fixtures or installed human Q2. Integrity, persistence, migrations, supported loading and live kernel policy still apply. MCP accepts the completed listed command through ordinary chat, not an executable Python payload; declared source-text inputs remain typed data under that command grammar.

# Technical specification — consolidated path to v3.5

**Date:** 2026-10-17. **Difficulty:** hard: cross-cutting architecture, immutable publication, effect custody and concurrent implementation reconciliation.
**Status:** specification for a planning-only deliverable; no implementation, component qualification, activation or deployment is authorized or claimed.
**Source baseline:** local working tree at HEAD `6a36dfc5b225128512ff761c076620866baea163`, with substantial pre-existing edits. Source observations below are not runtime acceptance. Line anchors are navigation aids; symbols and exact bytes take precedence as concurrent work continues.

## Scope, authority and output contract

This specification implements the requirements of `./.zenflow/tasks/strictly-follow-the-following-wo-6326/requirements.md` and supplements `./.zenflow/tasks/strictly-follow-the-following-wo-6326/source-inventory.md`. Both attachments were read: `./.zenflow-attachments/f371f4f2-db98-4d7a-a070-ced335f9f401.md` and `./.zenflow-attachments/25b96a78-7969-403a-887b-48cc8a5a5740.md`. Apply requirements → specification → planning → delivery verification. The requirements-first attachment excludes implementation phases/task breakdowns from this document. Zenflow's explicit instructions supersede both attachments' file-checklist instructions.

The next planning session produces the substantive `./path_to_v3.5.md` and the actionable checklist in the existing Zenflow plan, not a second checklist file. Future implementation work belongs after delivery review, with auto-start disabled. This session changes only this specification and its own structured step status. It does not create that roadmap, future to-dos or runtime changes.

The binding technical authorities are `./recipe.md`, `./skills.md`, `./tools.md` and `./toolskills.md`, read for component semantics, persisted IBS syntax, recursive contracts, preload/export/association approval, Tool identity/policy and effect recovery. `./docs/development-policy.md` controls development evidence. `./simplified_v3.md` §§1.1/9/10 controls global orchestration, the operator model and provider ownership. Older source observations in those guides are not blanket statements about today's ordinary retained path.

**Architecture premise:** a Recipe expresses the workflow; reusable PythonCode implements transformation, interpretation and business decisions; ToolSkills describe bindings; Rust supplies primitives and shared storage/transport/integrity/authority/accounting infrastructure. The presence of a Recipe is not an ownership proof. Infrastructure repairs may require Rust without creating a new Tool. No specialized `read_filter_reply`, Sempai-batch, validator-engine or reliable-workflow Tool is justified by this design.

## Technical context and evidence classification

The repository is a Rust Cargo workspace with Python executed by the pinned Monty/control worker, PostgreSQL-backed component/evidence/catalogue storage, and JavaScript WebUI consumers. Relevant dependencies already include `tokio_postgres`, `deadpool_postgres`, rustls, the Monty host/transport service and retained component parsers. No dependency installation or runtime build is needed for this planning artifact.

The roadmap must distinguish five states everywhere it makes a support claim:

- **Binding target:** required behavior in the canonical contracts.
- **Source-supported:** actual constructors/readers/callers support a bounded contract.
- **Locally accepted:** a named frozen caller/test/configuration has recorded acceptance; not necessarily the current merged bytes.
- **In flight:** source edits or qualification writers are present but their final applicable evidence is not established here.
- **Deployed:** requires explicit installed-instance evidence; none was collected for this task.

A status entry needs an owner, exact affected paths/symbols, evidence reference/date/scope, current-byte applicability, open gate and consumers. Chronological journals remain evidence, not competing authorities. Do not convert plan checkboxes or untracked source into acceptance.

## Current owner and interface evidence

| Area | Current evidence and reusable owner | Consequence for the consolidated design |
| --- | --- | --- |
| Global execution | `./crates/brassclaw_reborn_composition/src/global_monty_startup.rs`, `GlobalMontyOwner`; ordinary startup in `./crates/brassclaw_reborn_composition/src/runtime.rs`; `./crates/brassclaw_reborn_composition/src/global_task_factory.rs` | Reuse the existing global service, admission and supervisor. No per-chat VM, parallel root, new job execution loop or Rust agent loop. |
| Strict IBS | `./crates/brassclaw_engine/src/memory/instruction_builder.rs`, `build_ordered_instruction`; `./crates/brassclaw_engine/src/memory/retained_instruction.rs`, `compile_retained_recipe`/`retained_selection` | One UUID per component step, selected Recipe/variant/step link/order/layout and exact graph retained together. The legacy BuildInstruction alone is not the whole selection. |
| Safe data flow | `./crates/brassclaw_engine/src/memory/composition.rs`, `compose_typed_program`; `./crates/brassclaw_engine/src/memory/retained_inputs.rs`; `./crates/brassclaw_engine/orchestrator/global_mode.py` | Supported retained tasks already preserve source, bind typed task/result/constant inputs and keep results in Monty task state. Keep the substituting compatibility composer explicitly separate. |
| Preload and invocation | `./crates/brassclaw_engine/src/executor/retained_preload.rs:81`, `PreloadDeclaration::parse`; `./crates/brassclaw_engine/src/executor/retained_source.rs`, `InspectedRetainedProgram`; `./crates/brassclaw_engine/src/executor/retained_recipe.rs`, `run_step` | `python-preload/2`, dependency-first loading and fixed invocation generation exist. Default export or retained Recipe `invocations` selection is read by the inspector. Do not commission a replacement loader or use legacy top-level bodies as activated examples. |
| Retained native dispatch | `./crates/brassclaw_engine/src/memory/retained_tools.rs`; `./crates/brassclaw_reborn_composition/src/authored_monty_catalogue.rs:636`, `verify_implementation`; `./crates/brassclaw_reborn_composition/src/monty_kernel.rs` | Registration identity is checked against the selected Tool and capability. Native artifact identity/loading is checked through the kernel; reply has a specific packaged adapter. A row or artifact pathname is insufficient. |
| Authored activation | `./crates/brassclaw_reborn_composition/src/authored_monty_catalogue.rs`, `prepare_with_policy`/`restore_authored_locked`; `./docs/authored-catalogue-activation.md` | Existing V136 generation/receipt/CAS publication consumes trusted approvals; it does not revalidate usages. Formats 1/2/3 and routing disables have compatibility behavior. Packaged-base changes still require explicit compatible upgrade handling. |
| Pure approval boundary | `./crates/brassclaw_reborn_composition/src/authored_monty_catalogue.rs:395–502` | Coverage comes from exact Tool-usage combinations and narrowly recognized canonical generation coverage; uncovered non-root dependencies are rejected. Helper dependencies in an approved closure are not equivalent to independently approved pure execution steps. |
| Submission/deployment | `./crates/brassclaw_skills/src/review_submission_store.rs`; `./crates/brassclaw_reborn_composition/src/pg_review_submission.rs`; `./crates/brassclaw_reborn_composition/src/component_deployment.rs` | Complete immutable subjects, exact bases/dependencies, read-only preparation and explicit activation already exist. Preserve the original unreviewed receipt; do not introduce another submission or deployment service. |
| Sempai's mixed ownership | `./crates/brassclaw_skills/src/completed_turn_review_components.rs`; `./crates/brassclaw_reborn_composition/src/completed_turn_review/backend.rs:164–229`, `run`/`qualify`; `./crates/brassclaw_skills/src/completed_turn_analysis.rs` | The current Recipe wraps Rust evidence policy, response interpretation, candidate iteration and completion classification. Conversion is still required despite real Recipe execution and native reconciliation. |
| Flat flow gate | `./crates/brassclaw_engine/src/memory/retained_inputs.rs:204`, `monty_flow`; `./crates/brassclaw_engine/src/executor/retained_recipe.rs:614`, `run_step`; `./crates/brassclaw_reborn_composition/src/completed_turn_review/ports.rs` | Prepared flow is a flat `recipe-flow/1` list. `started.contains(step_id)` and next-occurrence checks deliberately reject repeated steps. Python branch/foreach interpretation alone does not supply durable repeated-effect admission. |
| Shared PostgreSQL policy | `./crates/brassclaw_pg/src/connection.rs:22`, `prepare`/`tls_connector`/`connect`; `./crates/brassclaw_pg/src/pool.rs`, `build_pool_with_max_size` | Parsed endpoint/TLS policy already exists for pools and dedicated sessions. The source connections plan's general/event-store divergence is historical, not a missing module to implement again. |
| Existing connection consumers | `./crates/brassclaw_reborn_event_store/src/lib.rs:218` delegates its standalone builder to the shared pool; `SharedPool` remains available; CLI migration and config lifecycle use a size-4 shared builder in `./crates/brassclaw_reborn_cli/src/commands/migrate.rs:112` and `./crates/brassclaw_reborn_cli/src/commands/config/pg_lifecycle.rs:91` | Audit actual pool injection/capacity/lifetime and justified exceptions. Do not claim all callers consolidated from these examples or replace the embedded cluster's bootstrap connection blindly. |
| Trusted review | `./crates/brassclaw_reborn_composition/src/pg_retained_q1.rs`, `./crates/brassclaw_reborn_composition/src/pg_workflow_review.rs`, `./crates/brassclaw_reborn_composition/src/pg_association_review.rs`; retained review/association stores in `./crates/brassclaw_skills/src/` | Reuse producers/readers and human-review facade. Parsing or individual usage review does not prove all eight validator workflows execute on ordinary admission. |
| Compiler/bootstrap work | `./crates/brassclaw_skills/src/prefix_compiler_components.rs`; `./crates/brassclaw_reborn_composition/src/bootstrap_compiler_fixture.rs`, `./crates/brassclaw_reborn_composition/src/bootstrap_compiler_validation.rs`, `./crates/brassclaw_reborn_composition/src/bootstrap_compiler_approval.rs`; installed catalogue wiring | Multi-step compiler, eight-case behavior records, exact-selection checks, installation qualification writer and private program wiring are present/in flight. Reconcile their final evidence; no second compiler, bootstrap store or generalization of the narrow exception by assumption. |

### Ongoing-plan coordination

| Existing plan owner | Material inspected | Required boundary/handoff, not a duplicate workstream |
| --- | --- | --- |
| Simplified v3 | `./simplified_v3.md`, particularly component/global-runtime/resource/cutover and §§9/10; `./docs/plans/simplified-v3-implementation.md` latest October 15–17 slices | Retain one lifecycle, instance-policy source, live limits and DB-only provider owner. Latest journal includes dependent MCP admission, Tool output ceilings, discovery-cap removal, iterative Monty values, shared serialization and kernel output custody. These are scoped local results or current work, not full deep-value/recovery/platform acceptance. |
| Validator v3 | `./validator_v3.md` §§1–3, class routes/acceptance and §7 interpreter handoff | Full submitted subjects, trusted evidence/admission, eight class-specific Recipes and protected roots remain this owner's responsibility. Its earlier body-inspector limitations must be updated against the current preload inspector, not used to justify another loader. |
| Monty composition | `./docs/plans/monty.composition.md` §§10/20/23–26/35 and relevant `./docs/plans/monty.composition.implementation.md`, `./docs/plans/monty.composition.coverage.md`, `./docs/plans/monty.composition.recipes.md`, `./docs/plans/monty.composition.recipe-implementation.md`, `./docs/plans/monty.composition.skill-recipes.md` sections | Reuse canonical migration roles, helper/usage decomposition, per-Skill command contracts and actual adapters. Appendix templates are designs, not allocated identities. Section 35 supersedes early “authored activation absent” snapshots. Older reply/history migration warnings require exact successor evidence, not unconditional reuse or a second migration. |
| Prefix upgrade | `./docs/plans/prefix_v3_upgrade.md` reconciliation table, Phase C continuation from line 2284, subsequent behavior/qualification text and remaining generation/activation/UI gates; `./docs/reborn/prefix-source-compiler.md` | Distinguish source-only quarantined compilation, trusted installation qualification, durable Generate admission, model designs/target tokenization, prefix activation and measured serving/cache quality. Reuse compiler/message/model/shared-source owners. Source checking and Redesign/Create remain prefix-owned; this roadmap addresses necessary ownership/handoffs, not the entirety of that plan. |

Recent resource evidence explicitly leaves strict decoding, deep owned DTO clone/drop, journal recovery, child/wait and actual live-profile depth acceptance open. Do not lift a transport/schema guard because iterative converters or serializers pass. Token budgets remain disabled by default; finite model context, transport/value ceilings, heap/compute limits and clocks remain independent. Preserve the existing live settings owner and actor acknowledgement rather than adding constants or treating a persisted edit as uptake. Monty allocation-count retirement follows its actual migration/status contract; no reinterpretation as bytes or silently active setting.

## Design approach: reference workflow and real reuse

### Reference semantics and component boundaries

Use the audit's **read text → select lines containing a literal → format → reply** baseline. Its established Monty design in `./docs/plans/monty.composition.md:429` filters the **numbered display text returned by one read**, not raw-source bytes or guaranteed whole-file coverage. Retain that precise bounded-preview meaning in commands, descriptions and output; it resolves the backend mismatch without inventing a raw-read primitive. Whole-file/raw-source search is a separate contract requiring completeness or a qualified grep/raw adapter.

The existing primitive in `./crates/brassclaw_first_party_extensions/src/coding/file.rs:32` accepts `path` and optional `offset`/`limit`; it returns `content`, `total_lines`, `lines_shown`, `truncated_by_default`, `path`. It checks mount/path/sensitive/binary/file-size constraints and produces numbered display lines. It is registered as `builtin.read_file` in `./crates/brassclaw_host_runtime/src/first_party_tools/mod.rs`; registration does **not** establish an already qualified retained Skill/binding/approval for the intended profile. Legacy `range`/`line_count` examples are not compatible by name.

| Workflow operation | Component responsibility and typed edge | Qualification/completion contract |
| --- | --- | --- |
| Prepare read binding | One actual class-13 UUID followed immediately by its associated class-22 export | No operation at bind/preload; selected adapter/artifact, exact association and current kernel policy are required. |
| Read bounded display text | One Tool usage takes validated nonempty `path`; returns the actual declared object | Default-cap preview is explicit. EOF/empty success differs from denial/failure; preserve truncation/completeness metadata. |
| Select literal lines | Pure class-22 export takes `content`, `substring` and reviewed `invert=false`; returns ordered list of strings | Case-sensitive literal substring semantics, no regex interpretation. Empty substring behavior is explicit (retain all returned lines); source-like characters remain data. |
| Format bounded report | Separate pure class-22 export takes selected lines and the declared read coverage metadata | Preserve order/Unicode, produce nonempty text even on no matches, and label preview/truncation. Do not claim raw matches or whole-file absence. Declare a small useful pure dependency to demonstrate qualified preload reuse without copying code. |
| Publish reply | One reply ToolSkill/executable pair receives the formatted answer | Use the qualified `host.post_reply(answer=...)` usage and its actual durable correlated receipt. Do not append another root reply. |
| History/finalization | Existing admitted chat's verified history/completion owner | One reply/history owner, retained final reference, truthful late failure; global Monty remains alive. |

These are logical workflow roles, **not invented UUIDs or insertable new host APIs**. Resolve compatible identities from the actual retained catalogue and canonical migration inventory. Where a compatible entry exists, publish a successor revision rather than duplicate it. Pure logic remains PythonCode, not a zero-Tool Skill. Every actual Skill has one Tool usage with an explicitly associated preloadable PythonCode interface. A Skill needs no dedicated execution Recipe. MCP exposure requires a separately qualified MCP-call Recipe/variant; internal-only usages are not automatically MCP-public.

A second genuine **read-only log-inspection Recipe** consumes the same selected filter and formatter helper UUIDs/revisions with different inputs (no copied source and no Sempai-specific adapter). It makes no source mutation. Reuse proof records both retained selections, their helper revision/checksum identities and independent values/results. Cross-Recipe reference reuse and pure dependencies are supported concepts independently of durable foreach; this reference does not need repeated-effect execution.

The six persisted component roles use `knowledge`/`stepnumber`, exactly one stable UUID per `include`, and explicit `step_link`. Typed `recipe-input-layout/1` under the retained Recipe's `input_layouts` maps task inputs, prior `result` paths and constants to step-local `inputs`. The retained `invocations`/default-export and `python-preload/2` reader, not prose or source concatenation, determines export selection. Copyable records must be emitted from the qualified fixture with actual UUIDs and complete constructor/envelope fields. Displayed examples need an automated fixture/prose agreement check, not another symbolic-only happy path.

Public variants require at least ten genuine intent examples, explicit separators/escaping and negatives for malformed/reordered/missing inputs. Literal separator characters inside values must either have qualified escaping or fail unambiguously before effects. Typed captures remain strings unless an explicit approved conversion is used. Deterministic eligibility is established by the actual caller (zero model calls), not an author flag. Shell and subagent usages always require Tier 1; this reference needs neither.

### Missing qualification contract: pure steps

The reference contains independently selected pure execution steps. The activation `covered` set does not generally admit these today. The prefix compiler has a closed, canonical graph exception and pure dependencies can be covered by an exact usage closure, but neither is a general standalone-component review contract.

The shared review/catalogue owner must represent trusted approval of an exact standalone pure component and dependency closure, its source/interface/checksum, applicable behavior and authored human-Q2 or verified noncircular system-seed provenance. Coverage must identify the executable actually selected and be checked during activation/restoration/task capture, with retained old evidence. A Recipe root being exempt from dependency coverage does not approve its pure dependencies. A forged label, source document, self-issued pass, unrelated usage approval or newly invented Skill association cannot satisfy this gap.

This is a logical missing interface, **not a proposed accepted JSON field/format**. Its concrete schema/writer/reader must be designed in the existing retained review/revision/activation owners, coordinated with validator-v3 and the compiler owner. Keep `skill-association/1` and `skill-association-approval/1` exact formats unchanged. Do not force pure code under a fake Tool closure, special-case the new reference graph as if it were general approval, or merge its independent filter/formatter operations into the read Tool just to make it activate. The roadmap must name this dependency before claiming a qualified published reference.

## Concrete authoring, publication and discovery interfaces

Existing supported contracts, not new submission infrastructure, anchor the future walkthrough:

- **Immutable revision:** `ComponentRevisionDraft::from_json` in `./crates/brassclaw_skills/src/component_revision.rs:66` reads `component-revision/1` with exactly `format`, `uuid`, `class_code`, `document`, `dependencies`, `association`. Skill associations are explicit retained bytes. Revisions/selection refs are distinct; Recipe documents hold stable UUIDs, while retained selections carry version/checksum. Do not add revision/export/flow fields to legacy constructors.
- **Submission:** `SubmitComponentReviewRequest` in `./crates/brassclaw_product_workflow/src/recipes.rs:248` carries `submission_id`, `candidate_bytes`, optional `expected_previous_version`, explicit `base` and exact `dependencies`. The server derives actor/provenance. `./crates/brassclaw_reborn_composition/src/pg_review_submission.rs:94` and `PgReviewSubmissionStore` enforce immutable subjects, allocation/base constraints and exact-ID retry semantics. A retained subject does not schedule/complete validation automatically.
- **Qualification:** structural Q1, contained behavioral observation, semantic consistency/human Q2 for authored changes and exact association approval remain distinct. First-party installation/upgrade uses reviewed package/artifact integrity plus noncircular Q1/behavior evidence without installed-instance human Q2. An installed operator/Sempai edit cannot select this mode through labels. Existing individual usage approval may be reused unchanged; new exact combinations need their required evidence.
- **Deployment preparation:** `POST /api/webchat/v2/component-deployment` consumes `PrepareComponentDeploymentRequest` (`activation_id`, `expected_generation`, `recipes` containing exact subject pins, workflow class and existing approval map). Complete Recipe subjects and exact dependency closures are required. `component_deployment::prepare` uses a read-only repeatable-read snapshot and returns an activation request plus preserved/replaced IDs and `catalogue_activated:false`.
- **Explicit publication:** send the unchanged prepared activation to `POST /api/webchat/v2/catalogue`. Publication rechecks subject checksums/graphs, active replacement bases, approvals and registered implementations inside the existing serialized CAS transaction. Unrelated active Recipes and routing disables remain unchanged. Shared replacement requires coherent affected Recipe subjects; no hidden update of unrelated workflows. Raw whole-catalogue replacement/withdrawal is a separate action.
- **Uncertain commit:** retain the original activation ID/request bytes and inspect/retry exactly. A stale-generation rejection permits new preparation; uncertainty does not. A historical receipt readback never republishes a withdrawn generation. Submission readback likewise uses the original immutable identity, not a new candidate/model call.
- **Ordinary use:** normal ingress selects against the published generation; task capture retains the exact Recipe/variant/layout/exports/dependencies/approvals/artifacts. Old captured work remains on its selection through replacement/withdrawal. Errors or begun failures cannot become Tier 2. Activation is not command-discovery qualification.
- **Discovery:** an owner-derived view projects active/approved, retained-only, draft, legacy and unsupported records from existing catalogue/source-export/review owners. Show exports, recursive inputs/results/defaults/effects, compatible binding and implementation identity, approval coverage, canonical command and real consumers. No second authoritative registry. MCP listing requires eligible approved canonical command Recipes and actual full-command qualification observations; active presence alone is insufficient.

The walkthrough's negative cases include missing/forged approval, uncovered pure dependency, unsupported adapter/export, exact-base conflict, concurrent generation publication, deliberately disabled routing, changed submission pins, unknown acknowledgement and restoration after withdrawal. Use the existing operator facade and route controls, not direct database patch instructions. `./docs/reborn/component-deployment.md` documents the existing user path; its old fixed 512-subject wording must be reconciled with current source's acknowledged `max_catalogue_recipes`/`max_catalogue_bytes`, not copied blindly.

## Workflow ownership: Sempai and shared review components

### Responsibility separation

The conversion uses the current private admitted review task and shared global flow. Native delivery still owns reservation, immutable source correlation, provider/model/prefix pinning, actual settlement and resource custody. Components own evidence selection policy, transformations, proposal interpretation, explicit item sequencing and business completion.

| Logical shared component family | Domain/Python responsibility | Native responsibility and actual owner to reuse |
| --- | --- | --- |
| Immutable record/history/exchange/effect readers | Select requested allowed references and typed bounds in the Recipe | Store query, checksum, correlation/access integrity; existing review backend/store/thread APIs, not a whole evidence-policy Tool. |
| Transcript/correlation/diagnostics/envelope | Select accepted-to-finalized boundaries, include available preceding history, exclude later turns, compose typed complete/incomplete result and exact raw bytes | Authenticate records/source identity and immutable provenance; current `Backend::qualify` checks are divided, not deleted. |
| Message/request preparation | Shared role/order/envelope construction plus small Sempai instructions; another non-Sempai reviewer consumes the same helper and one-call model usage | Admission-pinned model/provider/prefix/instructions and protected claims, transport, context/resource enforcement and actual request/answer retention. |
| Strict parsing and proposal interpretation | Python enforces the Sempai envelope, analysis, explicit candidate bytes/base (including null), allowed classes, exact dependencies and duplicate candidate policy | Duplicate-key-aware strict parser/finite data limits where Monty needs them; immutable source checks, host-derived identities and read-only integrity facts. |
| Candidate preflight/retention | Preflight the complete list before any write; Recipe chooses each independent item and aggregates actual receipts | Single-subject transaction and exact base/dependency conflict checks in `PgReviewSubmissionStore`; no Sempai-response or whole-list retention Tool. |
| Business completion | Pure comparison of validated proposals and actual receipts; explicit no-candidates/submitted-unreviewed/partial/incomplete/failed outcomes | Integrity/provenance-aware result write and actual native quiescence/accounting release, not a host decision that the review succeeded. |

The second **read-only completed-turn evidence audit Recipe** shares readers and transcript/correlation/bundle helpers with Sempai, makes no model call or candidate write, and can qualify as Tier 0 only after real eligibility evidence. Shared message/model construction additionally has a real non-Sempai reviewer consumer; the read-only audit cannot prove that reuse because it intentionally calls no model.

Evidence qualification preserves original outcome and failure after reply publication, accepted/finalized message references, withheld/redacted/missing records, original multiple model exchanges/Tool iterations, final model content versus actual posted reply and unresolved effects. Never rerun the original turn, infer a complete transcript from daily memory, or accept caller `evidence_complete:true` as an attestation. Store the actual selected qualification result and source/validator/occurrence/checksum references. Incomplete evidence is retained and stops before provider entry.

Request retention keeps distinct original host layout and effective provider-transformed layout (including adjacent-system-message merging), exact request/response/failure bytes, actual usage and replay identity. Configuration changes cannot repin an admitted review. No runtime fallback to mutable seed constants. Proposed code remains data and is never executed during response interpretation.

The entire proposal response fails on an invalid later item, duplicate key/identity, ambiguous field or invalid graph. Generic candidate preparation is separate from the domain envelope. Preflight all subjects before first write, but preserve transactional rechecks at each actual retention. Host-issued submission IDs retain the existing domain-separated attempt/response/index/checksum algorithm or an explicitly versioned compatible successor; a model cannot choose an old identity. Empty proposals are no-candidates, not a claimed export.

### Missing repeated-effect/continuation contract

Cross-Recipe reuse and effect-free pure dependencies can proceed without foreach. Sempai's independent per-candidate writes cannot. Current `monty_flow` generates only flat nodes; `RetainedRecipeExecution::run_step` rejects already-begun step IDs and validates the next flat occurrence. V129's `(attempt_id, operation)` journal cannot distinguish repeated single-candidate invocations.

The owning IBS/retained executor/journal contract must retain a checksummed validated flow selection, legal branches/item bindings/result edges and a unique host-verified occurrence per selected item, separate from attempt/service generation. Python chooses the next item/branch; Rust checks membership, occurrence freshness, binding and effect custody, not a hardcoded seven-operation order. A new occurrence must not be confused with replay of an earlier effect. This requires an explicit supported storage/reader contract, not adding arbitrary branch/foreach fields to Recipe JSON or trusting a model-provided loop index.

Each occurrence retains original typed input identity, pinned graph, positive dispatch count, intent before effect, exact arguments/idempotency key, answer/receipt and confirmed/unresolved state. Earlier successful receipts survive a later item failure; commit uncertainty uses original-ID readback and never a second model call, new candidate ID or automatic rerun. Initial conversion remains stop-only. Waits/children/cancellation must retain task ownership and resource budgets; no general crash-resume claim follows from durable records. Successor migration/compatibility readers must preserve V122/V127/V129/V133 evidence and old flat owners. Do not relax duplicate checks until this contract is accepted through ordinary callers.

### Native settlement and cutover boundaries

`./docs/reborn/post-turn-review-reconciliation.md` and `./crates/brassclaw_reborn_composition/src/completed_turn_review/reconciliation.rs` own the existing native follow-up. Release requires real TaskControl settlement, accounted native answers, exact provider outcome/accounting, immutable candidate-ID readback, persisted/read-back proof and an actual retained owner. Workflow acknowledgement, a Python result, an event row or operator note proves none of these. Lost native owners, unknown spend, unsupported accountants and conflicting evidence remain unresolved.

The existing component-deployment follow-up supplies management publication, not Sempai conversion. Preserve its semantics without marking evidence/interpretation/iteration work done.

Only future unreserved source events switch to the qualified successor under the original unique delivery identity and atomic fencing. Existing reservations keep their selected graph/native handlers, including failures/quarantine. Pure read-only comparison is allowed; shadow provider/effect execution is not. Rollback affects future admission/selection only. Compatibility readers and actual old artifacts remain until no task/checkpoint/quarantine/native owner needs them; no dual consumer or re-admission of uncertain work.

## Connection/shared-facility design

The aim is one owner **per genuinely common responsibility**, not one table/protocol/universal ledger. Similar record names do not establish shared semantics.

| Responsibility | Design and current reusable seam | Residual evidence/contract boundary |
| --- | --- | --- |
| PostgreSQL endpoint/TLS | `connection::prepare` parses driver URL/keyword grammar; checks every host/hostaddr, host/port cardinality and conservative locality; remote Disable fails, remote Prefer becomes Require, explicit local TLS remains enabled; `tls_connector` verifies certificates/hostname with native roots and bundled-root fallback | Existing source/tests are real support, not deployment evidence. Preserve exact policy; no browser-style certificate bypass for PG. Audit all production/standalone callers and documented embedded-bootstrap exceptions. |
| Pool/session lifetime/capacity | Instance composition injects pool clones where same DB/credentials permit; event store uses `SharedPool`; dedicated LISTEN sessions use shared `connection::connect` with owned polling/shutdown | Default pool 16 against embedded 20 leaves four only for a single such pool; separately reserved migration/admin pools and dedicated sessions need aggregate accounting. Pool replacement must not retry application SQL/unknown commits. |
| Authentication/admission | Existing operator-token facade plus `NativeProductAdapterRunner`, `ProductWorkflow` and durable inbound ledger | Protocol signature/credential/origin/ack timing remains adapter-specific. External senders are not operators. Inspect CLI/WebUI/non-webhook paths separately; no forced fake ProductAdapter for browser sessions. |
| Tool authority | Existing `instance_policy.rs`, stable Tool policy identity and retained capability services | Current instance rule and technical constraints before every dispatch across aliases/old artifacts, including retry/wait. Missing/conflicting mapping fails closed. Claims fence execution, not Tool grants. Legacy role/operation approvals disappear only in coordinated cutover. |
| Worker communication | Existing `./crates/brassclaw_monty_host/src/transport_actor.rs` and supervisor | One pipe/credit/receipt owner, correlation/completion inbox/control lane/deadline custody; preserve abandoned caller versus transport/worker/persistence failure outcomes. Do not remove an owner before resource release is proved. |
| HTTP/egress | Existing `ReqwestNetworkTransport` and product egress services | Share compatible clients, not protocol assumptions. Preserve DNS/destination/secret/response-size enforcement. Reconnect is not mutation replay permission. |
| Observation/replay | Existing durable events, projections and cursors | Reconnect replays retained observations or exposes a gap/snapshot-rebase. Never resubmit a task to rebuild UI state. Event logs are not effect ledgers. |
| Durable mechanics | Existing inbound/turn/Monty invocation/review stores | Share reservation, exact answer/readback/CAS mechanics only with at least two real consumers; retain domain identities, tables, settlement/release predicates and sensitive host-private refs. Unknown completion stays unresolved. |
| Settings/providers | Existing revision-checked settings/live actor publication and `PgProviderRepo` ownership under simplified-v3 §10 | Desired/effective and pending/failed uptake visible; task compute, transport deadlines, lease time and provider timeouts stay distinct. No file/env/JSON provider registry or automatic reactivation introduced by consolidation. |
| MCP lifecycle | Existing catalogue/qualification/chat bridge/server/provider gateway | Server stays alive; request-local advertise/connect follows final prefix composition just before provider send and disconnects on complete answer or reconciled failure/cancel. Streaming progress is not completion. |

MCP keeps its listed completed-command → new ordinary chat → correlated terminal response → supported close boundary. It accepts no Python and has no direct execution bridge. Qualified discovery refreshes on startup/restart and qualified catalogue changes; old advertised contracts/tasks stay fixed. Preserve in-flight dependency/admission work already recorded in the simplified journal; a duplicate connection scheduler or VM would regress it.

Shared effect mechanics obey the exact Skill retry contract: positive counts including initial dispatch, no reset on reclaim; only declared `confirmed_no_effect_transient`/`unknown_completion` with trusted read-only or durable deduplication evidence; same original arguments/key; fresh cancellation/policy/resource checks. Completed effects survive bad output, later failure or reply failure. Fatal worker recovery fences old generation and closes admission before supervised replacement/reconciliation; no second VM, Rust fallback or whole-workflow replay.

Startup/upgrade/shutdown reuse simplified-v3's migration owner and order: integrity/qualification and global Ready precede producers; users drain before embedded PG stops. Necessary separate credentials/databases remain isolated. Historical readers and successor migrations preserve IDs/counts/outcomes/uncertainty; applied migrations are never edited. Removing duplicate builders/retries/buffers/settings/recovery wrappers requires an actual consumer/retention map, not a naming comparison. Performance claims require measurements, not reduced line/step counts.

## Validators and prefix workflow decisions

The consolidated roadmap must retain explicit coverage for validator routes **0, 1, 2, 3, 13, 21, 22, 23**, with class 10 separately protected. Class 50 is historical Scaffold storage, not a target component type or a new validator route; preserve old pins and migrate actual future-use workflows to class-21 Recipes. Generic facts/strict parse/source/artifact inspection are technical operations; Monty Recipes select/aggregate checks. Full immutable candidate/base/dependency subjects and selected validator manifests remain distinct. A complete verdict requires every required rule result exactly once, no unknown/skipped/interrupted rule promoted to pass, actual provenance and relevant behavioral/semantic evidence. Candidate code is inspected as data except in the explicit constrained behavioral environment. Human Q2 cannot be written by the model/Recipe. Bootstrap qualification is noncircular; validators do not approve themselves. Existing parser/preload/association evidence is reused, not mistaken for executing eight ordinary validation routes.

Prefix execution is reviewed with the same responsibility test. Source selection/preparation, compilation orchestration, validation and publication remain explicit workflow components. The compiler primitive (if needed beyond current components) returns bounded artifacts, not a whole generation workflow. Current source compiler stages already use pure PythonCode plus repeated *distinct flat* hash steps and one Retain; this does not establish dynamic foreach support. Its eight-case producer/reader and installation writer need current merged-source/evidence reconciliation. Closed compiler graph coverage is not a universal approval service. Generation receipt verification, immutable source/model originals, jobs, target/capacity, activation and measured serving/cache evidence remain distinct. Do not infer Generate readiness from source-only quarantined package acceptance or block model-free builds on an already fresh model prefix.

## Guidance, authoring view and architecture enforcement

The future documentation changes shorten entry routing rather than add another repeated banner. Local passages must identify whether they describe the retained ordinary caller, a compatibility API, a historical result or a target gap. A single navigable support/status index points to owners and scoped receipts; it does not replace canonical component contracts.

Affected guidance includes `./AGENTS.md`, `./CLAUDE.md`, `./README.md`, `./.claude/rules/tools.md`, `./crates/AGENTS.md`, the four component guides, relevant older `./docs/agents-v3/` guides and the default route to `./docs/plans/zencoder-extension-plan.md`. Historical Domain-Skill, fresh-step-state, retired intrinsic, source interpolation and invocation-lease prescriptions must be quarantined at their point of use, not excused by distant precedence text. Preserve actual legacy warnings and historical evidence. Source comments in `./crates/brassclaw_engine/src/types/ibs.rs`, `./crates/brassclaw_engine/src/memory/composition.rs` and related entry points need path-specific descriptions. If development guidance changes, keep `./.agents/skills/reborn-feature/SKILL.md` and `./.claude/skills/reborn-feature/SKILL.md` byte-for-byte synchronized.

Each new Tool or changed workflow handler needs a semantic ownership record: candidate Recipe, actual reuse search/identities, exact missing primitive or shared-support gap, classification of each responsibility, selected retained implementation/binding/approval path and ordinary-caller failure/no-replay evidence. A cheap architecture/CI signal may require this record when registrations/handlers change, using existing tests/check infrastructure. It cannot infer compliance from a Recipe row, host-call count or regex. Reviewers inspect where choices execute. Domain-specific Python components are acceptable; a giant Python workflow or a universal execute-anything Tool is not.

## Affected source structure and logical interface changes

**This session's only file output:** `./.zenflow/tasks/strictly-follow-the-following-wo-6326/spec.md`. Planning/delivery artifacts are defined by requirements; no runtime file is changed now.

The future roadmap should associate each responsibility with these existing areas, not prescribe edits to every listed file indiscriminately:

| Change surface | Existing files/owners and expected kind of change |
| --- | --- |
| Checked reference library/fixtures | Component definitions/tests under `./crates/brassclaw_skills/src/`, native integration in `./crates/brassclaw_reborn_composition/src/runtime/tests/`; exact new fixture/module names determined after identity/reuse resolution. Fixture-backed authoring docs, not a second component store. |
| Standalone pure qualification | `./crates/brassclaw_skills/src/revision_store.rs`, `./crates/brassclaw_skills/src/review_selection_store.rs`, `./crates/brassclaw_skills/src/association_review_store.rs` and existing retained review owners; `./crates/brassclaw_reborn_composition/src/authored_monty_catalogue.rs` for verified coverage/publication/restoration. Logical independent approval evidence needs a concrete schema/writer/reader design; association formats stay unchanged. |
| Occurrence/flow support | `./crates/brassclaw_engine/src/memory/retained_inputs.rs`, `./crates/brassclaw_engine/src/executor/retained_recipe.rs`, `./crates/brassclaw_engine/orchestrator/global_mode.py`; `./crates/brassclaw_reborn_composition/src/completed_turn_review/ports.rs`, `./crates/brassclaw_reborn_composition/src/pg_monty_invocation.rs`; successor migrations only under `./crates/brassclaw_pg/migrations/` |
| Sempai decomposition | `./crates/brassclaw_skills/src/completed_turn_review_components.rs`, `./crates/brassclaw_skills/src/completed_turn_analysis.rs`, `./crates/brassclaw_skills/src/post_turn_request.py`; `./crates/brassclaw_reborn_composition/src/completed_turn_review/backend.rs`, `./crates/brassclaw_reborn_composition/src/completed_turn_review/mod.rs`, `./crates/brassclaw_reborn_composition/src/completed_turn_review/delivery.rs`, existing submission/reconciliation stores. Shared exports/readers/preflight/single-subject usage replace business decisions, not trusted custody. |
| Submission/inventory/UI | `./crates/brassclaw_product_workflow/src/recipes.rs`, `./crates/brassclaw_reborn_composition/src/pg_review_submission.rs`, `./crates/brassclaw_reborn_composition/src/component_deployment.rs`, catalogue/source-export owners, existing WebUI component/validation panels. Thin views over current facade; new DTOs only for demonstrated missing inspection/qualification support. |
| Shared connections/facilities | `./crates/brassclaw_pg/src/connection.rs`, `./crates/brassclaw_pg/src/pool.rs`, event-store/CLI/runtime consumers; adapter/workflow/authorization/transport/event/settings owners named above. Existing core policy is reused; remaining changes follow demonstrated caller/semantic gaps. |
| Validators/prefix coordination | Existing Q1/association/workflow review owners; `./crates/brassclaw_reborn_composition/src/installed_monty_catalogue.rs`, current compiler/bootstrap/source-export and live resource owners. Preserve concurrent migration allocation and exact evidence. |
| Architecture/guidance | Existing architecture tests/CI scripts and entry docs/rules listed above; no new general validator framework. |

The only new logical runtime contracts identified as necessary are standalone pure approval coverage and durable repeated-effect flow/occurrence support, plus any precisely demonstrated missing reader/preflight/single-candidate adapter. Their wire/storage names are deliberately not fabricated here. Generic system recovery, all remaining simplified-v3 work and all prefix features are not implicitly commissioned; required dependencies need named owners and acceptance gates in the roadmap.

## Verification strategy

### Verification for this specification/planning delivery

Review requirements coverage, source-path/symbol existence, contradictions/status boundaries and exact local link/path conventions; run `git diff --check` and a direct whitespace/path check of ignored artifacts. Confirm no runtime/configuration/deployment changes were made by this step. Review only this task's output; unrelated changes remain untouched. No Cargo, migrations, database, remote/provider calls or browser are justified solely for prose. Existing `./.gitignore` already contains required generated dependency/build/cache/log paths.

### Acceptance claims the future roadmap must attach to their real callers

| Claim family | Required positive and negative evidence |
| --- | --- |
| Reference and reuse | Ordinary intent/variant selects actual Recipe, exact output and helper UUID/checksum reuse in both workflows, no LLM; empty/EOF/no-match/default-capped preview; hostile strings/Unicode/separators; missing/invalid inputs; malformed outputs; effect-free preload; current policy denial; isolated concurrent tasks/attempts; exact reply/history; failed reply/output does not repeat read or reply; old/new activation coexistence and retained artifacts. |
| Qualification/publication | Forged/missing/stale pure or association evidence rejected; all variants/closures/preload exports checked; authored Q1/behavior/human-Q2 versus trusted seed provenance; preparation causes no effects; exact graph/base/subject/CAS conflicts; unrelated routing/override preservation; unknown commit exact retry/readback; restoration/withdrawal does not republish or rematch. |
| Sempai data/policy | Complete/missing/redacted/later-turn/failure-after-publication/multiple-exchange/unknown-effect evidence; incomplete stops before model; original/effective bytes and usage; duplicate-key/source-like/invalid later proposal rejected before first write; zero/one/many proposals; preflight conflicts and no proposed-code execution. |
| Sempai occurrences/custody | Per-item receipts/counts; later failure and unknown commit preserve earlier writes; duplicate/stale/cancelled occurrences rejected; live Tool block after prior item/wait; interrupts at intent/provider entry/response retention/candidate commit/ack/root settlement; no original-turn/model/candidate replay; retained native/accounting owners remain truthful. |
| Shared connections | URL/keyword/socket/hostaddr/mixed/query-host/TLS variants; verified/untrusted/wrong-host certificates; no downgrade; shared pool/dedicated LISTEN, pressure/loss/aggregate capacity and shutdown. Unknown SQL commit readback uses original identity, not reconnect-and-retry. |
| Adapters/authority/transport/events | Real CLI/WebUI/external/non-webhook callers; duplicate inbound and expired reservations; signatures/origin/auth/resource constraints; live block across aliases; stale/competing recovery; observer replay/gap with zero resubmissions; lost caller/worker/answer/persistence outcomes and credits; fatal generation fencing. |
| Validators/prefix | Eight actual class routes/full subjects/trusted verdicts and negative fixtures, protected-root/bootstrapping distinction; prefix source/compile/validate/publish choices in components, exact artifact provenance and qualification scope. Existing helper/compiler/usage approval cannot substitute for actual admission and completion evidence. |
| Upgrade/rollback/retirement | Old revisions/raw evidence/native owners/disables/provider and settings choices survive restart/upgrade; compatible artifact availability and restore; future-only cutover/rollback; no dual consumption; documented remaining unresolved records. Obsolete handlers/builders removed only after no retained consumer needs them. |

Evidence selection follows `./docs/development-policy.md`: coherent source reasoning before compilation, one focused regression at the catching layer and affected-package lint with relevant features, expanding only for changed boundaries. Real PostgreSQL/native worker/ordinary global product acceptance is mandatory for persistence/lifecycle claims; test doubles may bound model quality but cannot certify actual provider quality, installed-platform behavior or exactly-once external effects. Preserve frozen source/artifact/dependency/configuration/migration/effective-setting identities and report unchanged evidence reuse explicitly.

Existing test entry points to reuse or extend (commands are **future examples, not executed here**):

```bash
# Composition feature configuration matches the documented native caller family.
# Run only the relevant selection after source review and environment preparation.
cargo test --manifest-path ./Cargo.toml -p brassclaw_reborn_composition \
  --features skills-db,root-llm-provider,test-support \
  native_component_deployment_preserves_recipes_and_pins_review_subjects -- --test-threads=1

cargo test --manifest-path ./Cargo.toml -p brassclaw_reborn_composition \
  --features skills-db,root-llm-provider,test-support \
  native_authored_catalogue_activates_validated_usage_without_revalidation -- --test-threads=1

cargo test --manifest-path ./Cargo.toml -p brassclaw_reborn_composition \
  --features skills-db,root-llm-provider,test-support \
  native_review_reconciliation -- --test-threads=1

# Requires real acceptance PostgreSQL/TLS server DSNs declared by this test file.
cargo test --manifest-path ./Cargo.toml -p brassclaw_pg \
  --features connection-integration --test connection_policy -- --test-threads=1

# Pure compiler oracle only; not Monty/bootstrap/Generate acceptance.
python3 -m unittest discover -s ./scripts/prefix -p test_prefix_compile_logic.py -v
```

The deployment test is concurrently expanding compiler assertions; a test name alone is not evidence of unchanged scope. New reference/pure-approval/occurrence/validator tests must be named by their actual implementation owner; no nonexistent commands are prescribed. For changed Rust, use affected-package `cargo clippy ... --all-targets -- -D warnings` with the accepted feature configuration, not a mandatory whole-workspace sweep. Existing frontend Node test modules, route-descriptor tests, architecture checks and browser tests apply when those surfaces change.

Before future executable checks, read applicable crate guides and `./LOCAL_TEST_ENV.md` if present; use mandatory NVMe/disk cleanup/serialization rules in `./AGENTS.md` and current shared build coordination. This task performs no remote setup. Browser certificate acceptance, if later needed for a self-signed test UI, is confined to that browser context and cannot weaken PostgreSQL, provider or application transport validation.

## Coverage and completion contract for the planning handoff

This is a design-coverage crosswalk, not an implementation checklist. The roadmap must expand it into source-to-work/evidence dispositions and Zenflow milestones with dependencies, affected areas, positive/negative checks and completion evidence.

| Required source coverage | Specification disposition |
| --- | --- |
| Audit F1/F2 | Path-specific support table and fixture-derived real reference with preload/layout/association/publication, including pure-step approval gap. |
| Audit F3/F4/F5 | Three-way ownership rule; local legacy labels, short entry routing, synchronized development guidance, source-comment reconciliation and correct seed exception. |
| Audit F6 | Existing-owner status index, latest journal/appendix reconciliation and explicit source/local/deployed distinctions. |
| Audit F7/F8 | Actual Sempai responsibility conversion; owner-derived reuse view and semantic new-Tool/changed-handler gate. |
| Audit P0/P1/P2/P3 and complete reference acceptance | Guidance, concrete authoring/publication, narrowly scoped shared support, validators/prefix coordination and ordinary-caller ownership/evidence gate above. |
| Sempai steps 1–3 | Source/reuse/ownership map, two consuming Recipes and small native reader/model/single-subject boundaries. |
| Sempai step 4 | Flow/occurrence/schema/journal dependency, task isolation and no duplicate-rejection shortcut. |
| Sempai steps 5–7 | Transcript/evidence policy, complete/incomplete persistence, pinned shared message/model construction, strict whole-response interpretation and all-subject preflight. |
| Sempai steps 8–9 | Independent item effects/actual receipts, empty/partial/unknown outcomes, business completion versus native release. |
| Sempai steps 10–12 | Exact seed/authored qualification, actual reuse/negative interruption evidence and future-unreserved admission cutover/compatibility/retirement. |
| Sempai preservation and final review; both follow-ups | Original evidence/pins/private exposure/stop-only semantics; no hidden successor Rust policy; native reconciliation and deployment are reused but never counted as conversion completion. |
| Connections A/B | Responsibility/caller classification; already shared parsed PG policy, remaining lifecycle/capacity/exception and real TLS acceptance. |
| Connections C/D | Shared adapters/authority with protocol safeguards; one transport owner, reconnect/observer semantics and exact MCP lifecycle. |
| Connections E/F | Real two-consumer durable mechanics without universal semantics; counts/effects/reconciliation; components/settings/provider/upgrade retention. |
| Connections acceptance/cutover/completion | Full caller matrix, future-only fenced switch/rollback, removal only after retention proof, no performance/recovery/full-v3 claim by abstraction. |
| Requirements R1–R9 and D1–D5 | All design areas covered; planning still owes exhaustive crosswalk, substantive root roadmap, structured future list and delivery report. No absorbed plan is obsolete yet. |

Both `./docs/plans/sempai_v3.5.md` and `./docs/plans/simplify_connections_v3.5.md` remain requirement/evidence sources until **all** consolidated conversion, safety, real-consumer reuse, cutover, historical preservation and retirement acceptance is implemented and verified. Only then may their obsolete status point to the accepted consolidated successor. The four ongoing v3 plans retain ownership of unrelated open work. Neither this specification nor the future roadmap closes full-v3, automatic crash resume, exactly-once external execution, model-quality or performance gates.

## Specification review record

The design was reviewed against the supplied requirements, both workflows, all four component guides, the audit and both complete v3.5 proposals. Current source was cross-checked for shared PG policy/consumers, exact submission/deployment shapes, preload/input/activation boundaries, Sempai business logic and flat occurrence enforcement, plus current compiler/bootstrap and resource journal slices. No material product decision required clarification; the bounded numbered-display preview follows the existing composition example and is explicitly not a raw/whole-file guarantee.

Outstanding runtime contracts are future work with named owners, not unresolved implementation in this planning step. Planning must recheck concurrent compiler/resource edits and evidence before assigning remaining work or promoting support claims. No runtime tests or deployment were performed by this specification session.

### Review verification and drift keys

Local documentation verification on 2026-10-17 found all referenced existing paths, balanced code fences, no implementation checkboxes and no trailing whitespace. `git diff --check` passed for the working tree; that is whitespace evidence only, not certification of unrelated changes. `git check-ignore` confirms this specification is retained in the existing ignored task-artifacts directory. No Cargo or runtime checks were run. Source-symbol review corrected the strict IBS name to `build_ordered_instruction` and the Sempai dispatcher to `Backend::run`.

The following SHA-256 values identify key inspected working-tree inputs at final specification review. They are drift detectors, not signed approval or a complete build manifest; the next session must reinspect changed inputs and their consumers.

| Input | SHA-256 |
| --- | --- |
| `./crates/brassclaw_pg/src/connection.rs` | `511b3a6f86591813163e37b38b11f2dfcc5e64bc3ae8080414128c8a10305a01` |
| `./crates/brassclaw_reborn_composition/src/authored_monty_catalogue.rs` | `1a2002e7be0f53fa1a983cc423927ad946aeebe17d7b8f957ba2ebf41bdcf04c` |
| `./crates/brassclaw_engine/src/memory/retained_inputs.rs` | `67e327fc800e397baf7b5714b0677a0a541bdc28e79634a5c202b3b8094c7bec` |
| `./crates/brassclaw_engine/src/executor/retained_recipe.rs` | `9bc1dbed3a5fa2bd48fb860dcd5b2c98a2766202832cd32da751a806fad7d545` |
| `./crates/brassclaw_reborn_composition/src/completed_turn_review/backend.rs` | `b0b7c2d30f95d47c961190b09e4d5f665323be9655db111def81ef71b4155c20` |
| `./crates/brassclaw_reborn_composition/src/bootstrap_compiler_approval.rs` | `11880987e166cb60eca057109319418d757769425448f22b9bfb83edc691a00d` |
| `./docs/plans/prefix_v3_upgrade.md` | `aa102248a4589f55bee404950862676f032fb1f059b42535ada1fe4c7317005c` |
| `./docs/plans/simplified-v3-implementation.md` | `40e67ed74f700d75217253b518a8d30abfdab72c78e6b3bd7c167d465f044ae3` |
