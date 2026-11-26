> **Current scope / source correction — 2026-11-26 (F145):** Historical transition mindmap. Its ALL-security-off, old engine/Monty and direct fallback goals are superseded by current global Monty execution, typed immutable task selections, current kernel Tool policy and successful repair-queue handoff before error-to-No-Match/Tier-2. Keep dated reasoning as history, not active runtime instructions or a completion certificate. See [implementation-status.md](../implementation-status.md) for current scope.

> **Recipe architecture precedence (2026-10-06):** This document preserves an
> earlier plan or implementation record. Its component granularity, input
> substitution, fresh-step state and mutable-version descriptions are superseded
> where they conflict with [recipe.md](../../recipe.md). One component per Recipe step
> permits internal PythonCode composition; IBS must pin immutable versions,
> including nested components, and preserve typed task input/result flow.
> Do not implement obsolete examples as new requirements.

# Mindmap — Phase H (and overall v3 Plan)

> **Prompt/prefix precedence — 2026-10-27:** this thinking aid retains historical
> sequences, including the placeholder flow. For new work the
> [four-rule contract](../reborn/model-token-limits.md#prefix-selection-pair-design-and-assembly--binding-target-2026-10-26)
> and [Prefix implementation plan](../plans/prefix_v3_upgrade.md) take precedence
> over those entries: generate an immutable finished prefix for the concrete
> provider/model pair, sharing its saved accepted design revision across the
> generator, Kohai and same-pair Sempai. Kohai formats only the dynamic Orchestrator
> prompt first. Connected/enabled Sempai corrects that already formatted prompt
> with its own generated reviewer prefix and target-pair design and returns the
> final dynamic prompt. Kohai inserts the intended finished prefix unchanged
> exactly once before it; it does not format the return again. The complete-request
> guard follows assembly.

> **Living thinking aid.** Re-read before every step. Update after every
> thinking pass (big picture → categorize → detail). Keeps reasoning shallow +
> fast, prevents OOM, prevents re-deriving settled decisions. Add new thoughts
> under the right section; keep entries short. This is the single source of
> "what we already decided" so we never loop.

---

## 0. How to use this file

1. Before each action: re-read **§1 (locked philosophy)** + **§3 (tiers)** +
   the **§5 redundancy map**.
2. Never re-derive a locked principle (§1) or an already-collapsed redundancy (§5).
3. When a new question appears, write the question + its resolution here, then act.
4. If a change is large/complex → write a nested subplan in this folder and link
   it from §8; run it before resuming the parent step.

---

## 1. Locked architectural philosophy (do NOT re-derive)

1. **ONE main process per user input.** From InputStage to the posted answer,
   the whole processing is **one sole process**, orchestrated + supervised by
   Monty from the start. It runs **until the user's prompt is answered** (best
   possible answer = the kohai/sempai system's main purpose). Then history is
   stored and the main process exits. The agent-loop IS this one process.
2. **ONE authority** = Monty (the Python orchestrator). Every tool invocation
   is a **first-class `host.*` callable in the Monty namespace** — Monty calls
   tools by name (e.g. `host.resolve_intent(user_input=...)`). The
   `__execute_action__` string-intrinsic was **retired in C.1** (it was the
   Model-A dispatcher, consumed only by the retired `default.py`). The
   policy/lease/gate/event-emission wrapper that used to live in
   `handle_execute_action` is now **mode-gated** (C.4): OFF in Matching-Mode
   (Q2+ validated components run as intended), ON in Non-Matching-Mode (an LLM
   is involved), with per-layer operator overrides from
   `reborn_security_settings`. An LLM **never** executes anything itself — it
   only writes Python that Monty runs. (Future: an MCP bridge lets the LLM call
   tools / gather info **through Monty** — still routed via the orchestrator,
   never a classical direct-MCP path.)
3. **Only the basic mode's beginning is built-in.** Phase 1 (receive the
   prompt, start the main process, **start the intent-matching-system**) is
   the ONE built-in exception. Everything else is **Instructions** — a
   component, most often a **Recipe**, but also possibly an **Action** or
   other instruction component. From Phase 2 onward (intent, Matching-Mode,
   Non-Matching-Mode, validation, component-creation, kohai-sempai) it is all
   instruction/recipe-driven, so functionality changes need **no code changes
   — only the recipe is altered**. (Pragmatic now: the intent system itself
   uses the already-existing Rust `resolve_intent` / `fetch_for_turn`; the
   recipe/instruction-driven second-VM version is **future work**.)
4. **Two modes, not three runtimes:**
   - **Matching-Mode** (intent matched) → composition fetches the recipe by id,
     splits **rust part / orchestrator part**, loads rust, assembles the
     python+instructions, **returns the assembled plan to Monty**; Monty runs
     it step by step. The recipe decides Tier 0 (no LLM) vs Tier 1 (LLM-guided).
   - **Non-Matching-Mode** (no match) → recipe/instruction-driven (only the
     basic mode's *beginning* is built-in): orchestrator assembles chat-history
     + question + **base-prompt prefix (~250k→1M tokens, precompiled)**, calls
     the LLM, posts the answer, saves a thorough history, then kohai/sempai
     mint new components so the LLM is not needed next time. Alterable with no
     code changes (prompt additions per query type, different prefixes).
5. **Rust first-party handlers stay permanently** (shell, memory, …) — they
   ARE the tools. v3 artifacts (recipes / skills / toolskills / tools / python
   leaves) are the **knowledge of how to use** the tools.
6. **Complexity lives in recipes, not Rust.** "What to inject / prepend vs
   replace / which tools to call / how to format" is **encoded in the
   recipe**, not in Rust prompt-path variants. No "extra version of
   everything" in Rust.
7. **Tiny reusable components are the crucial thing.** A task = compose small
   modules + tell Monty how to use them. Reuse / recycle across many recipes.
   Goal: a library of **hundreds** of components so any task is "add modules +
   recipe". Good components → many tasks via different recipes calling the
   same components.
8. **Every LLM prompt is assembled by the orchestrator**, step by step,
   telling each system what to do (recipe / non-match / validation /
   component-creation / kohai-sempai). The **kohai is always last** — it swaps
   **placeholders → prefix (base-prompt) chunks**.
9. **Recipe syntax is dual-nature.** Recipes (+ the composition system) need a
   **clever syntax** that is **human-readable + logically constructed** AND
   **machine-readable exact logic** that **always reproduces the same
   orchestrator + Rust results**. Goal: change behaviour with **no code
   changes — only the recipe is altered**.

---

## 2. Big picture (one main process, one authority)

```mermaid
flowchart TD
    U[User input] --> IN[InputStage — last_user_text]
    IN --> RC[RecipeStage — intent system: match?]
    RC --> D{intent result}
    D -- match --> MM[Matching-Mode]
    MM --> COMP[Composition: fetch recipe by id, split rust/orchestrator, load rust, assemble python+instructions, return to Monty]
    COMP --> RT{recipe needs LLM?}
    RT -- no --> T0[Tier 0 — Monty runs baked PythonCode, NO LLM]
    RT -- yes --> T1[Tier 1 — orchestrator assembles LLM prompt, injects PK once] --> L1[LLM call] --> C1[Monty runs post-LLM tool steps]
    D -- no match --> NM[Non-Matching-Mode — recipe/instruction-driven routine, alterable no code changes]
    NM --> P2[orchestrator assembles standard prompt: chat history + question + base-prompt prefix ~250k-1M] --> L2[LLM call]
    L2 --> SAVE[post answer + save thorough history]
    SAVE --> KS[kohai/sempai mint new intent/skill/recipe/tool so LLM isn't needed next time]
    T0 --> AR[AssistantReplyStage]
    C1 --> AR
    KS --> AR
    AR --> END[Main process exits — orchestrator bookend]
```

Key: **Matching-Mode = Tier 0 (deterministic) + Tier 1 (LLM-guided)**;
**Non-Matching-Mode = Tier 2 (built-in)**. All three are **orchestrated by
Monty**.

---

## 3. The three tiers (Matching-Mode = Tier 0/1; Non-Matching-Mode = Tier 2)

| Tier | Trigger | LLM? | Shape | Monty's job |
|------|---------|------|-------|-------------|
| **0** | match + `!llm_call_required` | none | tool calls baked into `PythonCode` leaves | run the PythonCode in the sandbox, emit reply |
| **1** | match + `llm_call_required` | yes (guided) | recipe hands the LLM prior-knowledge / a plan; post-LLM tool steps baked | assemble the LLM prompt + inject PK once → after LLM, run the baked tool steps |
| **2** | no match | yes (Non-Matching-Mode) | **recipe/instruction-driven** non-match routine (only the basic mode's *beginning* is built-in): chat-history + question + base-prompt prefix (~250k→1M); alterable with no code changes; after reply, kohai/sempai mint new components | orchestrate the non-match routine + the creation routine |

**Tier 2 is NOT "raw LLM".** It is a **recipe/instruction-driven** non-match
routine — only the basic mode's *beginning* is built-in. The orchestrator
assembles chat-history + question + base-prompt prefix, calls the LLM, posts
the answer, saves a thorough history, then kohai/sempai mint new components so
the LLM is not needed next time. Because it is recipe-driven, it is alterable
with no code changes. The LLM never executes tools itself — future MCP calls
route back through Monty.

---

## 4. Component library vision

- **Hundreds** of tiny components: `Tool` (class 0, Rust handler), `Skill`,
  `ToolSkill`, `PythonCode` leaf, `Recipe`, `Extension`, `Intent`.
- A task = pick modules + write a recipe that tells Monty how to compose them.
- Reuse aggressively: the same `ls` ToolSkill feeds a Tier-0 listing recipe, a
  Tier-1 search-and-summarize recipe, a Tier-2 exploratory turn.
- Validation components (Q2) are themselves just more components in the same
  library, validated by the base trusted extensions (chicken-and-egg solved).

---

## 5. Redundancy collapse map (R1–R11 → resolution)

| ID | Redundancy | Resolution (new philosophy) |
|----|------------|------------------------------|
| **R1** | engine→composition→engine round-trip (items fetched by engine, stashed as JSON, handed back to re-assemble via `assemble_pkr_from_items`) | **ONE assembly** in composition (Matching-Mode step 2); agent-loop consumes the carried result once. No re-assembly. |
| **R2** | `override_content` parallel Rust prompt path | **DROPPED** (already reverted). Replace-vs-prepend is a **recipe-encoded** signal, not a port branch. |
| **R3** | `TierZeroLlmGuard` fake always-erroring LLM stuffed into the Tier-0 facade | **DROP** the guard. Tier-0 is deterministic — the facade must **not require** an `LlmBackend`. (Engine builder refactor → nested subplan if large.) |
| **R4** | two `OrchestratorLookup` methods (`run_step_zero` + `run_tier_zero`) both `load_thread` + degrade | **one shared `load_thread`** helper; keep two **thin** entrypoints (Tier-0 runs PythonCode, Tier-1 assembles the PK bundle). |
| **R5** | 4+1 duplicate `recipe_hint: None` request-build sites | **one real copy site** (PromptStage reads the stash); the rest stay `None`. |
| **R6** | six vestigial Q2 fields on `PkrAssemblyResult`, built in 3 places, dropped at the map | **remove the dead fields** from the struct → stop building-then-dropping. |
| **R7** | `recipe_hint` + `recipe_rust_context` as two stashes traveling together | **one `RecipeStash { orchestrator_items, rust_items }`** (touches agent-loop state serialization → nested subplan if risky). |
| **R8** | two execution models (Model A engine `ExecutionLoop` vs Model B/C agent-loop) | **RESOLVED**: agent-loop owns production (the one main process); **Model A retired**. (Large deletion → nested subplan.) |
| **R9** | dead `None`-branch of `assemble_prior_knowledge_with_hint` (never hit in prod Tier-1) | thin test helper or **delete** once Model A is gone. |
| **R10** | over-built `TierZeroOrchestrator` facade (6 deps, composition sets 1) | **slim** to what production actually wires. |
| **R11** | Tier-1 dual injection (FIND-15) — recipe reaches the LLM **twice** (prepended into prompt AND re-assembled by Python step-0) | **ONE injection**: the orchestrator assembles the LLM prompt once (per ground-truth 2), injects PK once; post-LLM execution **carries** the same assembled PK (does not re-assemble). |

---

## 6. New Phase H proposal (simplified)

**Already done (stand):** H.0–H.12.5 (recipe struct, retrieval/intent wiring,
V061, three-tier stage scaffolding, H.10/H.11 dispatch, H.12.1–H.12.5
engine↔agent-loop bridge + `PgOrchestratorLookup` + `PgThreadEngineStore`).
These are the **machinery**; the rethink changes **how it is driven**, not the
plumbing.

### H.12.6 (reshaped) — Tier-1 single injection + small collapses

- Composition **assembles prior-knowledge once** (Matching-Mode step 2) and
  **carries one result** (R1). No engine→comp→engine round-trip.
- The orchestrator **assembles the Tier-1 LLM prompt once** and **injects the
  assembled `orchestrator_content` once** (prepend) (R11). Honor
  `override_prompt_creation` **uniformly** as a recipe-encoded replace flag —
  no separate Rust port path (R2 stays dropped).
- Post-LLM `CapabilityStage` **carries** the same assembled PK and hands the
  baked tool steps to **Monty** (R11 second half).
- **Fold** the shared `load_thread` (R4); **remove dead `PkrAssemblyResult`
  fields** (R6).
- **Slim** the `TierZeroOrchestrator` facade so Tier-0 does not need the fake
  LLM (R3/R10). If the engine-builder refactor is large → nested subplan.

### H.12.7 — Tests + final verification + mark Phase H done

- Tests through the caller (agent-loop Tier-0 / Tier-1 / Tier-2) per testing rules.
- Both configs green (default + `--features skills-db`).
- Mark Zenflow steps `9d94d6cb` / `1a0a9eac` / `d401cc45` Completed.

### Model A retirement (nested subplan, run before Phase H closes)

- Delete the engine `ExecutionLoop` recipe path (R8).
- Delete the Python step-0 shims: `__retrieve_docs__`, `__list_skills__()` /
  `select_skills()`, the `__assemble_prior_knowledge__` re-assembly entry
  (R9). The agent-loop becomes the **only** production runtime (the one main
  process).
- Reframe Tier 2 in the plan as a **recipe/instruction-driven non-match
  routine** (only the basic mode's *beginning* is built-in; alterable with no
  code changes); not raw LLM.
- Update the "two execution models" notes throughout `saved_plan_to_v3.md` →
  "one main process (agent-loop); Model A retired".
- Note the future **MCP bridge** phase (LLM calls tools via Monty).

### R7 stash merge (nested subplan only if serialization-risky)

- Merge `recipe_hint` + `recipe_rust_context` → one `RecipeStash` on
  `LoopExecutionState`. If the state-serialization/SEC-02 clear touches too
  many sites → spin a subplan; else fold into H.12.6.

---

## 7. Overall plan adjustments (post-rethink)

- **One main process** language everywhere; remove "Model A production / Model
  B/C tests-only until switchover" framing.
- **Only the basic mode's beginning is built-in** (the one exception);
  everything else is **Instructions** (Recipe / Action / other component).
- **Tier 2 = recipe/instruction-driven non-match routine** (orchestrated by
  Monty, alterable with no code changes); only the basic mode's *beginning* is
  built-in. Not raw LLM.
- **LLM = helper only**; every LLM prompt assembled by the orchestrator;
  **kohai always last** (placeholders → prefix chunks); future MCP bridge
  routes tool calls through Monty.
- **Component library** is the long-term lever: more tiny modules + recipes,
  fewer Rust branches.
- Validation-system + self-improvement phases (Q1–Q7) build on the same
  recipe/component model — no separate machinery.

---

## 8. Open items / needs a subplan

- [ ] **R3/R10 facade slim** — engine `TierZeroOrchestrator` builder no longer
  requires `LlmBackend` for the no-LLM path. (Likely nested subplan.)
- [ ] **R8 Model A retirement** — delete engine `ExecutionLoop` recipe path +
  Python step-0 shims. (Large → nested subplan.) Run before Phase H closes.
- [ ] **R7 stash merge** — only if H.12.6 folding proves serialization-risky.
- [ ] **Intent system recipe/instruction-driven second-VM version** — FUTURE;
  for now use the already-existing Rust `resolve_intent` / `fetch_for_turn`.
- [x] **B — Dual-nature recipe syntax** (subplan
  `subplan_problem_stepB_recipe_syntax_of_saved_plan_to_v3.md`): keep
  `step_link`/IBS as the machine form (untouched); add a concise
  human-readable explanation per variant (`RecipeVariant.description`) + Q1
  gate + WebUI surface. **Run FIRST.** **DONE (B.1–B.5; both configs green).**
- [ ] **C — Monty-as-main-process reframe (Option 2, LOCKED).** Supersedes the
  "Model A retirement" framing. Neither current model fits: Model A (Python
  `run_loop` outer loop but LLM-driven) nor H.12 Model B/C (Rust agent-loop +
  per-step Python sandbox — "Rust running the show"). Target: Monty (Python) is
  THE one main process, recipe/intent-driven; **retire the Rust agent-loop stage
  pipeline as the driver entirely**; Rust = pure host. Reworks shipped H.10–H.12.
  Subplan rewritten
  `subplan_problem_stepC_model_a_retirement_of_saved_plan_to_v3.md`.
  Locked sub-decisions: D-C1 = **cross-turn persistent** (one VM/conversation) +
  D-C2 = **NEW built-in basic-mode orchestrator** `crates/brassclaw_engine/
  orchestrator/basic_mode.py` + `BASIC_MODE_ORCHESTRATOR` const (NOT a restructure
  of `default.py` — `default.py` is deleted in C.7 as the sole caller of the
  retired meta-primitives; the old `default.py`/`DEFAULT_ORCHESTRATOR` stay
  untouched until C.7). Host calls are **first-class `host.*` callables** bound
  into the Monty namespace (C.1) — NO `HostSkill` interface (dropped). Run after
  B (done) → **C.4.5** (Phase HI folded into Step C — common component syntax +
  composition-system, prerequisite for C.5; forks F1–F5 locked: F1=A IBS-universal
  machine form, F2=C recipe-first, F3=A structural PythonCode-includes, F4=A-modified
  composer-returns-parts + Monty-writes+runs via `host.run_program` [Monty 0.0.16
  has no exec/eval/compile — verified], F5=B fold into C.4.5) → C.5/C.6/C.7 → A.
- [ ] **A — reshaped H.12.6** (collapse R1/R4/R6/R11, Tier-1 single injection)
  then **H.12.7**. Run after C.

---

## 9. Decision log (append-only)

- **R8 (execution model):** agent-loop owns production (the one main process);
  Model A retired. Monty orchestrates every case; future MCP bridge routes LLM
  tool calls through Monty. — *locked prior turn.*
- **Ground-truth correction (this turn):** ONE main process per user input,
  supervised by Monty start-to-answer. **Basic mode is built-in** (the one
  exception); everything else is a recipe. Two modes: **Matching-Mode**
  (intent match → composition fetches recipe, splits rust/orchestrator,
  returns assembled plan; recipe decides Tier 0 vs 1) and **Non-Matching-Mode**
  (no match → built-in LLM + base-prompt prefix ~250k–1M + thorough history →
  kohai/sempai mint new components). **Every LLM prompt is assembled by the
  orchestrator** step-by-step; **kohai is always last** (swaps placeholders →
  prefix chunks). Tier 2 is NOT a recipe and NOT raw LLM. `CLAUDE.md`
  upgraded with the full ground truth.
- **Second correction (this turn):** narrowed the built-in surface to **only
  the basic mode's beginning** (Phase 1). Everything else is **Instructions**
  (Recipe / Action / other component), so **Phase 2 + Non-Matching-Mode are
  recipe/instruction-driven and alterable with no code changes** (different
  prompt additions per query type, different prefixes). Added the **dual-nature
  recipe syntax** requirement (human-readable + machine-readable deterministic).
  `CLAUDE.md` + this mindmap updated.
- **Intent system (this turn):** the basic mode's built-in knowledge is to
  **start the intent-matching-system**. The intent system is recipe/instruction-
  driven **in principle** (ideally a second Python VM), but since most intent
  code already exists in Rust, we **use the existing Rust** `resolve_intent` /
  `fetch_for_turn` for now and leave the recipe-driven second-VM version as
  **future work** — only do what is necessary for a working intent system.
- **Sequencing + B scope (this turn):** order is **B → C → A**. **B** scope
  narrowed — the `step_link` formula stays as-is; the dual-nature requirement
  is met by a concise **human-readable explanation** of what happens, carried
  alongside the machine `step_link`/IBS form. Main gap: `RecipeVariant` has no
  prose description (only `variant_key`). Subplan written
  (`subplan_problem_stepB_recipe_syntax_of_saved_plan_to_v3.md`). Decisions
  D-B1 (add `RecipeVariant.description`) + D-B2 (required at Q1, legacy exempt)
  pending user confirmation.
- **B done (this turn):** D-B1 + D-B2 confirmed (add `RecipeVariant.description`,
  required at Q1 for v3 variants, legacy exempt, `step_link` untouched). B.1 field
  + 2 round-trip tests; B.2 Q1 gate `check_variant_descriptions` + 3 unit + 1
  integration test through `component_validator`; B.3 verification-only (read
  rides along via opaque `RecipeDetail.recipe` JSON; no authoring route yet);
  B.4 docs (`CLAUDE.md` + `03-recipe-system.md` §1.1); B.5 both configs green
  (default 599 / skills-db 610 lib tests, clippy clean). Next: **C** (Model A
  retirement subplan).
- **C reframe (this turn — Option 2 LOCKED):** the H.12 production path
  (`execute_tier_zero_channel`'s Rust `for step in &steps { execute_code }`) is
  "Rust running the show, using Python only to execute each step separately" —
  architecturally wrong. Neither Model A (Python `run_loop` but LLM-driven) nor
  H.12 Model B/C (Rust drives) fits. Target: Monty (Python) = THE one
  long-persisting main process, recipe/intent-driven; **retire the Rust
  agent-loop stage pipeline as the driver entirely**; Rust = pure host
  (capabilities/stores/retrieval/LLM-as-helper/sandbox); Rust must not do step
  sequencing. Reworks shipped H.10–H.12. Grounded: host-fn surface (existing +
  missing: `__resolve_intent__`/`__fetch_recipe__`/`__compose_orchestrator__`/
  `__post_reply__`/`__save_history__`); current driver `TurnRunnerWorker` →
  agent-loop stages (`canonical.rs`). CLAUDE.md + C subplan rewritten. Sub-
  decisions LOCKED: D-C1 = **cross-turn persistent** (one VM/conversation) +
  D-C2 = **NEW built-in basic-mode orchestrator** (`basic_mode.py`, NOT a
  restructure of `default.py`; `default.py` deleted in C.7). [Earlier this line
  recorded D-C1/D-C2 as pending + D-C2 as "restructure `default.py`" — corrected
  2026-09-03 per the user's new-orchestrator lock; see the Phase HI redirect
  block at the end of this mindmap.]
- **C.4.5 fork locks (this turn — Phase HI folded into Step C):** the Phase HI
  common-component-syntax effort is folded into Step C as **C.4.5** (F5=B),
  keeping C.5/C.6/C.7 numbering. Five foundational forks locked:
  **F1=A** — IBS `BuildInstruction` (`rust_steps` + `orchestrator_steps`) is the
  universal machine-readable form for ALL classes; per-class `step_link` resolves
  to it (no class-specific machine shape). **F2=C** — `recipe` (21) FIRST
  (align the Step B dual-nature to the common contract as the reference), then
  extend to the other classes one at a time. **F3=A** — structural PythonCode
  component-includes resolved at compose time (a body's component-placeholder is
  inlined with the referenced mini-PythonCode component's body — one function
  each, like an include); `{{vars.slotN}}`/`{{user_input}}` stay for variable
  substitution of prompt data. **F4=A-modified** — the composer
  (`host.compose_orchestrator` rewrite, C.4.5.17) returns the **parts**
  (skills + PythonCode pieces + variable bindings), NOT a baked program string;
  Monty receives them, assembles, **writes code** (LLM-helped via
  `host.kohai_complete`), and **runs** it via `host.run_program` (Monty 0.0.16
  has NO `exec`/`eval`/`compile` builtin — verified in the git checkout; a host
  callable creating + driving a `MontyRun` is the only way to run a dynamic
  code string). **All orchestration is inside Monty — not the composer, not the
  driver.** The composer's LLM-helped code writing feeds the kohai-sempai loop
  → optimise a recipe OR mint new python-code components usable next time
  (after Q1 validation). Full approach + C.4.5.0–C.4.5.19 slices in
  `./docs/agents-v3/subplan_problem_stepC4_5_common_component_syntax_of_saved_plan_to_v3.md`.
- **Host-call dissection (this turn — for C.1 / builtin_stuff_v3 Step 27):** the
  19 existing `__host_call__` intrinsics + 4 missing (`__resolve_intent__`/
  `__compose_orchestrator__`/`__post_reply__`/`__save_history__`) dissected into
  the EXISTING v3 vocab (Tool/ToolSkill/PythonCode/Skill/Recipe/Catalogue) — NO
  invented "HostSkill". Disposition: **17 new `host.*` Tool rows**
  (resolve_intent, compose_orchestrator, post_reply, llm_complete, retrieve_docs,
  get_reduction_rules, get_actions, record_skill_usage, fetch_component,
  resolve_component_by_name, validate_component, check_signals, emit_event,
  save_checkpoint, transition_to, check_budget, log_budget_warning); **2 reuse**
  (`__list_skills__`→`builtin.skill_list` Step 16; `__regex_match__`→`pc-regex-match`
  Step 20.x.2); **3 meta-primitives** (no Tool row: `__execute_action__`/
  `__execute_actions_parallel__`/`__execute_code_step__` — they ARE the dispatcher,
  reusing Steps 1–19 + 27.*); **2 recipe-only over existing tools**
  (`host-save-history`→`builtin.memory_write`; `host-assemble-prior-knowledge`→
  `host.retrieve_docs`+`host.get_reduction_rules`+PythonCode). New catalogue
  `builtin-host` (class 23). Rust `handle_*` backing fns STAY as the impl behind
  the `host.*` Tool rows; Monty + future MCP share one `__execute_action__`
  surface. **Authored (COMPLETE):** Step 27.0 reuse-map + 27.1 (resolve_intent) +
  27.2 (compose_orchestrator) + 27.3 (post_reply) + 27.4 (save-history recipe) +
  27.5 (llm_complete/retrieve_docs/get_reduction_rules) + 27.6 (dispatch
  meta-primitives + get_actions) + 27.7 (component-store: record_skill_usage/
  fetch_component/resolve_component_by_name/validate_component) + 27.8
  (regex_match + list_skills reuse unification) + 27.9 (VM-control: check_signals/
  emit_event/save_checkpoint/transition_to/check_budget/log_budget_warning) +
  27.10 (recipes: host-assemble-prior-knowledge + host-non-match-llm-answer) +
  27.11 (ExtensionCatalogue `builtin-host`) — all in `builtin_stuff_v3.md`, in
  order. Next: Phase C Rust implementation (C.1–C.5).
- **Orchestrator/Executioner re-think (this turn — user rejected the "two-layer
  Rust-engine + recipe-layer" model as wrong):** BrassClaw has an **Orchestrator**
  (Monty/Python — the brain; runs the one main process; reads Recipes/Instructions;
  decides sequencing; assembles prompts; calls tools by name) and an **Executioner**
  (Rust — the muscle; holds precompiled **Tools + ToolSkills**; executes one when
  called; does NOT sequence; has NO recipes). Consequences that correct Step 27:
  (1) **A host call is EITHER a Rust Tool/ToolSkill OR an Orchestrator Recipe —
  not both.** Step 27's "Tool+ToolSkill+PythonCode+Skill+Recipe per host call"
  5-tuple is a category error → bloat. (2) **`__host_call__`'s 23-arm `match`
  (orchestrator.rs:641-801) IS the over-engineering** — it is a second, hardcoded
  dispatch path parallel to `__execute_action__(name)` (:1064). The "complete
  overhaul" = **one tool registry** so host capabilities register like any
  first-party tool and the orchestrator invokes them by name through the SAME
  `__execute_action__` surface. (3) **Bare Rust helpers must be dissected into
  Tools/ToolSkills**, not hidden as intrinsics: `intent_system::resolve_intent`
  → registered `host.resolve_intent`; `format_orchestrator_content` +
  `parse_orchestrator_channel_steps` → registered `host.compose_orchestrator`.
  (4) **Reclassify the 23:** genuine execution primitives (llm_complete,
  retrieve_docs, get_reduction_rules, fetch_component, resolve_component_by_name,
  record_skill_usage, validate_component, get_actions, check_signals, emit_event,
  save_checkpoint, transition_to, check_budget, log_budget_warning) → registered
  Tools/ToolSkills, NO recipe; multi-step compositions (non-match-llm-answer,
  save-history, assemble-prior-knowledge) → **Orchestrator Recipes** calling
  EXISTING tools, NO new Rust; `post_reply` → **Orchestrator Skill** (the act of
  emitting the answer), not a Tool+Recipe pair; `__execute_action__`/
  `__execute_actions_parallel__`/`__execute_code_step__` → the dispatcher itself
  (meta-primitives, no row). (5) **"Rust created on call" = Rust only EXECUTES on
  orchestrator call; new Rust = a new Tool/ToolSkill; there are NO recipes for
  the Executioner.** (6) **Precompilation/on-demand answer:** Rust is AOT — true
  runtime code-loading needs cdylib+`dlopen` plugins (future). PRACTICAL now:
  tools are **statically precompiled into the binary** but held in a **registry**
  and **resolved+bound by name on demand** via `__execute_action__`. "Loaded like
  modules on demand" = registry lookup + lazy binding, NOT runtime compilation.
  (7) **The Composition-System simplification the user is probing:** the IBS
  two-channel split (`rust_steps` pre-loads ToolSkill binding / `orchestrator_steps`
  runs PythonCode) may be **collapsible to one orchestrator channel** IF tools are
  registry-resolved+bound inside `__execute_action__` in one step — the separate
  `rust_steps` pre-load channel becomes redundant. This touches `build_instruction`
  / `BuildInstruction` / `retrieval_source` / every Tier-0 recipe → a real design
  decision, not a quick fix. **OPEN (need user lock):** D-C3 = unify host-call
  match into the `__execute_action__` tool registry (the overhaul) AND D-C4 =
  collapse IBS to single-channel orchestrator recipes (drop `rust_steps`
  pre-load) — or keep two-channel and only do the registry unification.
- **Meta-primitive challenge (this turn — user: "why would the orchestrator call
  __execute_action__?"):** grounded that ALL THREE intrinsics
  (`__execute_action__`/`__execute_code_step__`/`__execute_actions_parallel__`)
  are consumed ONLY by `default.py` (the Model-A Python orchestrator being
  retired) — `__execute_action__` :740/:807/:889, `__execute_code_step__` :1123
  (the per-step Tier-0 executor = the retired Rust/Python per-step loop),
  `__execute_actions_parallel__` :837/:1454. Proposal (pending user confirm):
  (a) **`__execute_action__` string-intrinsic → GONE**; tools become
  **first-class callables in the Monty namespace** — recipe PythonCode calls
  `host.resolve_intent(user_input=...)` directly. The ONE thing that survives is
  the **policy/lease/gate/event wrapper** now inside `handle_execute_action`
  (:1254) — it moves INTO each `host.*` callable binding (transparent to the
  orchestrator). (b) **Unification: the Monty namespace IS the tool registry** —
  bind=load (static precompiled fn OR cdylib-loaded fn), call=execute (wrapper
  runs), unbind=unload at end of main-process task. ONE mechanism; the future MCP
  bridge uses the SAME registry (no Python intrinsic needed). (c)
  **`__execute_code_step__` → GONE** (Model-A per-step relic; under Option 2 the
  VM runs the recipe's PythonCode as one continuous program). (d)
  **`__execute_actions_parallel__` → either a small Python helper
  `pc-host-execute-parallel` calling several `host.*` callables concurrently, OR
  a thin Rust intrinsic if shared gate/lease is easier** — OPEN (user pick).
- **Two Tool Systems (this turn — user LOCKED):** (1) **built-in** tools +
  ToolSkills precompiled into the Rust binary from the start; (2) **kohai/sempai-
  minted** tools + ToolSkills compiled as **separate cdylib crates**, **loaded
  dynamically at runtime, on demand by a Recipe, unloaded at the end of the
  orchestrator main-process task.** Same registry/namespace mechanism as built-ins
  — only the load source differs (static fn vs `dlopen`-ed cdylib). This is the
  Composition-System de-bloat lever. TODO (next): add this as a plan step in
  `saved_plan_to_v3.md`; rewrite `CLAUDE.md` + all plan steps to this architecture
  (delete obsolete wrong-idea text).
- **Wrapper removal → mode-driven security (this turn — user LOCKED):** the
  `handle_execute_action` security wrapper (policy/lease/gate/event) is NOT
  deleted; it becomes **mode-driven + operator-toggleable**. **Matching-Mode
  (intent match → validated recipe): wrapper OFF by default** — a validated
  recipe follows a distinct path; its tool calls (incl. outbound HTTP) execute as
  intended, no runtime babysitter. **Non-Matching-Mode (LLM involved): wrapper ON
  by default** — the LLM generates the path, so the runtime guard engages.
  **WebUI: a global security-settings panel where each wrapper layer can be
  disabled separately** (operator control per deployment). So the wrapper layers
  exist as code, dispositioned by mode + operator toggles, not unconditionally
  applied and not universal. **LOCKED (user final):** no babysitting of validated
  components — **ALL runtime security OFF in Matching-Mode**, including
  sensitive-tool self-scoping (filesystem/subprocess/HTTP/secret do NOT
  scope-check on intent-match); validated Q2+ components execute as intended,
  full stop. **Non-Matching-Mode (LLM involved): wrapper ON.** **Q1 components
  are NEVER accessible** — they sit in the Queue-System; the SEC-01 gate returns
  only Validated (Q2+) components to Rust/Orchestrator, so Q1 can never run and
  is irrelevant to runtime security (no grace-period needed). **WebUI global
  security panel: each wrapper layer operator-toggleable per deployment.**
  Policy for the LLM-involved path = **bind-time namespace filtering** (compose
  binds only profile+grant-permitted tools); Matching-Mode bypasses it.
- **Mechanism classification LOCKED (this turn — user answered the 5 open
  points); stale Step 27.0 table is re-fixed as follows:**
  (1) **LLM invocation = Kohai-mediated; NOT a Rust tool.** Orchestrator composes
  the prompt (Recipe) + adds a prefix-placeholder → sends to **Kohai** (Python).
  Kohai saves the prompt. **Case 1 (Sempai connected):** Kohai adds an
  optimization-prefix → Sempai optimizes → returns WITHOUT prefix → Kohai saves
  the optimized prompt beside the original → Kohai adds the provider-LLM prefix
  (the one for that placeholder) → sends to provider LLM. **Case 2 (no Sempai):**
  Kohai saves the prompt → adds the provider prefix → sends. Both: Kohai receives
  the answer, saves it beside its prompt, returns it to the Orchestrator.
  **`handle_llm_complete` / `LlmBackend` RETIRE as Rust host tools.** Rust↔LLM
  never talk directly — only over the orchestrator/Kohai.
  (2) **`fetch_component` + `resolve_component_by_name` = Tools (KEPT).** Not
  obsolete — components aren't only tools; prior knowledge still assembles.
  (3) **`retrieve_docs` + `get_reduction_rules` = DROPPED.**
  `assemble_prior_knowledge` → **Recipe, fallback when NO prefix is present**
  (adds basic "what is going on" info so the LLM understands context).
  (4) **`compose_orchestrator` = Tool (REWRITE — Rust part significantly reduced;
  Recipe + Component structure reworked to match).** `post_reply` = **conditional**:
  Rust-only chat access → Tool; orchestrator may post directly → Skill + Recipe +
  PythonCode component. **(RESOLVED = A1 → Tool; see below.)**
  (5) **`memory_write` = Recipe** that saves chat content via a **shared
  SQL-saving tool** to the **same store Kohai saved the LLM prompt** (same
  SQL-saving tool). Storage-not-DB is what we avoid. If every interaction in a
  chat were a matched process, the chat wouldn't need saving at all.
- **Grounded this turn (informs the residual forks):** a generic Rust HTTP
  first-party tool ALREADY exists — `crates/brassclaw_host_runtime/src/
  first_party_tools/http.rs` (so Kohai can reach the provider LLM by calling it,
  no new Rust needed for transport). The Kohai/Sempai system already lives in
  `crates/brassclaw_interceptor` (mode/packet/proposal_sink/pg_store/config).
- **Residual forks RESOLVED (this turn — user + code grounding); Step 27 intro
  + 27.0 table re-authored to the locked classification:**
  **(A) = A1 — `post_reply` is a Tool.** Grounded: Monty VM is sandboxed
  (`orchestrator.rs:568-582` — `ResourceLimits` + `PrintWriter::CollectString`,
  no socket); the chat/WebUI is fed by Rust-side `ThreadEvent` broadcast
  (`event_tx`) consumed by the ingress. Python reaches the chat ONLY via a Rust
  host fn or the `FINAL` return — both Rust-mediated. So only Rust touches the
  chat window → `post_reply` = Tool. **(B) = yes —** Kohai (Python) calls the
  existing `first_party_tools/http.rs` HTTP tool to send the prompt to the
  provider LLM; no new Rust. **(C) = reuse `builtin.memory_write` (Step 11) —** it
  IS the existing SQL-saving Tool; both Kohai (persist prompts+answers) and the
  `host-save-history` Recipe call it; no new SQL tool. **(D) = ALL stage-machinery
  verbs RETIRED —** `save_checkpoint`/`transition_to`/`check_budget`/
  `log_budget_warning`/`emit_event`/`get_actions`/`record_skill_usage`: the
  Orchestrator owns thread state (it knows where it is in its own step sequence);
  the agent-loop stage pipeline is no longer the driver; chat event emission goes
  via `host.post_reply`. **Next:** re-author substeps 27.1–27.11 one-by-one to
  this locked classification.

- **Step 27 re-authoring PASS COMPLETE (this turn).** All 7 todos done:
  - **27.5** → RETIRED `host.llm_complete` (+ `handle_llm_complete`/`LlmBackend`);
  DROPPED `host.retrieve_docs` + `host.get_reduction_rules` (prior knowledge =
  fallback Recipe, no retrieval verbs).
  - **27.6** → RETIRED `__execute_action__` (+ `handle_execute_action` per-call
  wrapper → mode-driven security), `__execute_code_step__`, `host.get_actions`;
  KEPT `__execute_actions_parallel__` as the Python helper
  `pc-host-execute-parallel` (fans out to bound `host.*` callables, not a Rust
  intrinsic).
  - **27.7.1** → RETIRED `host.record_skill_usage` (Q-D); 27.7 header "Three host
  calls" (fetch_component / resolve_component_by_name / validate_component kept).
  - **27.9.2–27.9.6** → ALL RETIRED (Q-D): emit_event / save_checkpoint /
  transition_to / check_budget / log_budget_warning; 27.9 header "One KEPT host
  call" (check_signals only); chat event emission goes via host.post_reply.
  - **27.10.1** → `host-assemble-prior-knowledge` = FALLBACK Recipe (only when NO
  prefix present), no tool bindings, one PythonCode formatter adding basic context.
  - **27.10.2** → `host-non-match-llm-answer` = Kohai-mediated Recipe (assemble
  prompt + prefix-PLACEHOLDER → hand to Kohai → answer back); NO `host.llm_complete`.
  - **27.10.3 (NEW)** → introduced `host.kohai_complete` Tool (the ONE new tool
  implied by the Kohai-mediated LLM model) — wraps the existing
  `brassclaw_interceptor` ingress (wiring only, like `host.resolve_intent`); Kohai
  does save / optional-Sempai / provider-prefix / `first_party_tools/http` /
  save-answer. Added to the 27.0 Tools table; net-new `host.*` count 7 → 8.
  - **First-class-callee sweep** → all 8 `__execute_action__("host.X", …)` calls
  in Step 27 converted to `host.X(…)` (resolve_intent, compose_orchestrator,
  post_reply, fetch_component, resolve_component_by_name, validate_component,
  regex_match, check_signals). `__execute_action__("shell", …)` in the already-
  shipped Steps 1–26 left as-is (out of scope: user scoped the obsolescence pass
  to not-yet-done steps only).
  - **27.11 `builtin-host` catalogue** → rewritten to the locked classification:
  8 net-new Tools, 4 reused, 3 Recipes, 1 Python helper, RETIRED/DROPPED section;
  task_groups trimmed (main-process-control / llm-via-kohai / component-store /
  vm-control); child_component_ids pruned to KEPT components only; closing note
  updated. Consistency grep: all remaining Step-27 mentions of retired names are
  in RETIRED/DROPPED markers or "No host.llm_complete" notes — no stale ACTIVE
  references.
- **Net Step-27 classification (LOCKED + authored):** Tools = resolve_intent,
  compose_orchestrator (rewrite), post_reply, fetch_component,
  resolve_component_by_name, validate_component, check_signals, kohai_complete
  (8). Reused = builtin.memory_write, first_party_tools/http, builtin.skill_list,
  pc-regex-match. Recipes = host-non-match-llm-answer (Kohai-mediated),
  host-assemble-prior-knowledge (fallback), host-save-history. DROPPED =
  retrieve_docs, get_reduction_rules. RETIRED = llm_complete (Rust) + 7 stage
  verbs (Q-D) + __execute_action__/__execute_code_step__.
- **Next:** Phase C Rust implementation — C.1 tool registry + first-class
  callables, C.2 reclassify host calls, C.3 cdylib dynamic loading, C.4 mode-driven
  security + WebUI panel, C.5 basic-mode orchestrator script, C.6 production driver
  switch, C.7 retire dead Model-A code + both configs green; then A (reshaped
  H.12.6) + H.12.7.

- **C.1 FEASIBILITY RESOLVED (this turn) — the `host.X(...)` first-class-callable
  mechanism, grounded in the unmodifiable monty v0.0.16 source**
  (`/Users/ollama/.cargo/git/checkouts/monty-1fcd393c2a7c36ca/142807b/crates/monty`):
  - `RunProgress` has only 5 variants — `FunctionCall`, `OsCall`, `ResolveFutures`,
    `NameLookup`, `Complete`. **There is NO `AttributeLookup` variant**; attribute
    access (`LoadAttr` op) is handled INTERNALLY by Monty via `py_getattr` on known
    heap types — it never suspends to the host.
  - `MontyObject::Function{name,docstring}` is the host-callable stub: returned from
    `NameLookup` → when called → `RunProgress::FunctionCall`. This is the EXISTING
    scripting.rs pattern (registers flat tool names like "shell").
  - `MontyObject::Dataclass{name,type_id,field_names,attrs,frozen}` is
    host-constructible and supports attribute access reading `attrs`. **BUT** the
    compiler emits `CallAttr` (NOT `LoadAttr`+`CallFunction`) for `obj.m(args)`
    (compiler.rs:1771-1815; kwargs→`CallAttrKw`; *args→`CallAttrExtended`).
    `CallAttr`→`py_call_attr` (dataclass.rs:267) returns **TypeError "not callable"**
    for any attr stored in `attrs` (dataclass.rs:295-297). So storing `Function`s in
    a `host` Dataclass's attrs **BREAKS**.
  - **The ONLY viable `host.X(...)` path:** inject a `host` Dataclass with **EMPTY
    attrs** via `NameLookup("host")`. Then `host.resolve_intent(prompt=…)` →
    `CallAttr` → `py_call_attr` → attr not in (empty) attrs + public (no `_`) →
    `MethodCall("resolve_intent", [self, …])` → surfaces as
    `FunctionCall{function_name:"resolve_intent", method_call:true, args[0]=<self>,
    kwargs=[…]}` (run_progress.rs:678-686). Host dispatches on the **bare tool name**
    with `method_call==true`, **skipping args[0] (self)**. Namespace "host." is
    implicit (the Dataclass name); recipe PythonCode still writes `host.X(...)` exactly
    as locked. Confirmed all 8 net-new tool names are public (no underscore) → all
    take the MethodCall branch.
  - **Net C.1 mechanism (LOCKED by feasibility, not a new design choice):**
    (1) orchestrator `NameLookup` arm returns a `host` Dataclass (empty attrs) for
    "host"; (2) `FunctionCall` match adds bare-name arms for the 8 net-new + reused
    tools, each skipping `args[0]` when `method_call==true`; (3) retire
    `__execute_action__`/`__execute_code_step__` arms; (4) `__execute_actions_parallel__`
    RETIRED entirely (NOT a Python helper — Monty is single-threaded, so "call N tools"
    = a sequential recipe with N steps; a `pc-host-execute-parallel` helper would
    degrade to sequential anyway); (5) dissect
    `intent_system::resolve_intent` → `handle_resolve_intent`; fetch/split formatters
    → `handle_compose_orchestrator`; add `handle_kohai_complete` (interceptor ingress)
    + `handle_post_reply`. **Next:** implement C.1 starting with the `host` namespace
    injection + registry dispatch skeleton.
- **C.1 SLICE 1 SHIPPED (`6a1d9d63`, this turn) — `host.resolve_intent` first-class
  callable.** First net-new handler: wraps the existing
  `intent_system::resolve_intent` SQL fn (the whole intent system = ONE Tool —
  wiring, not new logic). Mirrors `handle_fetch_component`'s cfg pattern:
  `#[cfg(feature="skills-db")] { … }` + `#[cfg(not)] -> no_match`. Returns a
  Python dict the orchestrator dispatches on — `match {component_id,
  component_class_code, step_link, component_name}` / `disambiguation
  {candidates}` / `no_match` / `error {error}`. Bare-name arm
  (`"resolve_intent" if call.method_call`, self-skip `args[1..]`, kwargs
  passed). Scope from thread identity (tenant/user/agent/project). clippy green
  both configs (default 5.13s, skills-db 5.21s). Disk rule applied (95%/11Gi →
  scoped `cargo clean -p brassclaw_engine`).
- **compose_orchestrator scope observation (DEFER candidate):** the locked plan
  flags `host.compose_orchestrator` a **REWRITE** ("Rust part significantly
  reduced; Recipe + Component structure reworked to match"). That rewrite is
  coupled to the Recipe/Component-structure rework (a larger cross-cutting
  change), so it is NOT a pure C.1 wiring slice like resolve_intent. Wiring the
  OLD `fetch_recipe_split_result` behind the callable would preserve the old
  architecture the user rejected. → compose_orchestrator's working handler lands
  WITH its rewrite in a later C substep (after the Recipe/Component rework); C.1
  ships the registry mechanism + resolve_intent + post_reply + kohai_complete
  (all wiring) + retired meta-primitives. post_reply (chat-socket reply event)
  + kohai_complete (wraps `brassclaw_interceptor` ingress) are independent of
  compose_orchestrator and proceed now.
- **C.1 SLICE 2 SHIPPED (`post_reply`, this turn) — `host.post_reply` first-class
  callable.** Sync handler (no `.await`). Appends `ThreadMessage::assistant(text)`
  to `thread.messages` + emits `EventKind::MessageAdded { role:"assistant",
  content_preview }` via `event_tx` + `thread.events` (the chat-window surface).
  Wiring over the existing `handle_emit_event` tail path (`ThreadEvent::new` +
  `tx.send` + `thread.events.push` + `updated_at`). A1-locked: only Rust owns the
  chat socket, so the Orchestrator hands its final answer to this Tool. Empty text
  → no-op. Bare-name arm `"post_reply" if call.method_call` (self-skip `args[1..]`,
  kwargs + `thread` + `event_tx` passed). clippy green both configs.
- **C.1 PLACEMENT RESOLVED (this turn) — where the `host.*` registry lives.** The
  23-arm `match` C.1 replaces is in `execute_orchestrator` (orchestrator.rs:527,
  called ONLY from `loop_engine.rs:476` — the Model-A engine path). The LIVE
  production Tier-0 path is `execute_tier_zero_channel` → `scripting::
  execute_code_with_skills`, which dispatches tools as **bare-name** `MontyObject::
  Function` stubs (scripting.rs:1363-1380) — it does NOT use `__execute_action__`
  (scripting.rs:2679 "Dispatch logic moved to orchestrator.rs"). So: the C.1
  `host.X(...)` arms are in `execute_orchestrator` = the **future production
  dispatch that C.6 activates** (C.6 replaces `TurnRunnerWorker→canonical.rs` with
  a cross-turn persistent Monty session running the basic-mode orchestrator; C.7
  retires `loop_engine`/`ThreadManager`/`ExecutionLoop` scaffolding + reworks the
  H.12 bridge). The current `scripting.rs` Tier-0 path is what C.6 RETIRES as the
  driver. → C.1 arms are correctly placed (plan-correct: C.1 targets the
  `execute_orchestrator` match per saved_plan C.1 text); they are dormant now and
  activated by C.6. Do NOT also add the registry to `scripting.rs` (that path is
  being retired). `execute_orchestrator` has NO direct unit tests.
- **META-PRIMITIVE RETIREMENT EXECUTED (this turn — all 3 retire uniformly, NOT to a
  Python helper).** User course-corrected: `__execute_actions_parallel__` RETIRES
  entirely (Monty is single-threaded → a `pc-host-execute-parallel` helper would
  degrade to sequential; "call N tools" = a sequential recipe with N steps). Deleted:
  (1) the 3 match arms (orchestrator.rs:665-708); (2) the 3 handler fns
  (`handle_execute_code_step`, `handle_execute_action` [the security wrapper —
  policy/gate/lease/event, retired by mode-driven security], `handle_execute_actions_parallel`)
  + the 2 now-dead helpers they exclusively owned (`execute_single_action`,
  `execute_single_action_with_inline_retry`) + `interrupted_result_needs_refund`;
  (3) the 2 direct-call tests (`execute_action_does_not_set_empty_snapshots...`,
  `execute_code_step_emits_code_execution_failed_event`) + their `InventoryErrorEffects`
  helper; (4) `tail_chars` (only used by the deleted `handle_execute_code_step`) + its
  dangling intra-doc link in `tail_utf8_bytes`; (5) `execute_orchestrator`'s now-unused
  `policy`/`gate_controller` params prefixed `_` (still passed by `loop_engine.rs:476`,
  the Model-A caller C.7 retires). Cascade verified bounded: `summarize_action_calls_for_log`,
  `python_json_to_action_calls`, `ModelCapturingLlm`, `PythonActionCall`,
  `build_orchestrator_inputs`, `parse_outcome`, `json_to_thread_messages`,
  `tail_utf8_bytes`, `bounded_return_value` all STAY alive (kept arms + direct unit
  tests). `default.py` (`DEFAULT_ORCHESTRATOR`) still calls the retired names — it is
  Model-A-only (loaded solely by `execute_orchestrator`, which has NO direct unit
  tests; its `run_loop` is not exercised by the segment-reduction tests that slice
  `..helpers_end` before `run_loop`) → latent runtime breakage absorbed by C.7 which
  deletes `default.py` + `execute_orchestrator` together. Docs swept: module header +
  scripting.rs:2679 comment + saved_plan C.1 + builtin_stuff 27.11. **C.1 code complete;
  next C.2** (reclassify remaining `__*__` arms → `host.*` / recipes / retired).
- **MODEL-A TEST MODS DELETED (this turn — pulled C.7 forward; user-authorized).** The
  retirement broke 14 lib tests in `executor::loop_engine::tests::*` (13) +
  `runtime::manager::tests::running_thread_can_install_then_use_new_tool_without_user_bounce`
  (1): those tests drive `loop_engine` → `execute_orchestrator` → `default.py`, whose
  `run_loop` calls the now-retired `__execute_action__`/`__execute_code_step__` →
  NameError → `ThreadOutcome ≠ Completed`. They are C.7's explicit "Model-A engine
  tests" deletion targets, inseparable from the meta-primitive retirement (default.py
  is the sole caller). User authorized deleting the ENTIRE `loop_engine::tests` mod
  (−1599 lines) + ENTIRE `runtime::manager::tests` mod (−955 lines), pulling C.7's
  test-deletion forward. The ~17 passing tests in those mods go too (all Model-A engine
  path). No production code touched (test-only `#[cfg(test)] mod`). No dead-code cascade
  in loop_engine/runtime production (still wired into the agent-loop until C.6/C.7).
  **Verified green both configs:** clippy `--all-targets -D warnings` + `cargo test --lib`
  (default 545 passed / skills-db 556 passed, 0 failed) + `cargo check -p
  brassclaw_reborn_composition` (full downstream chain compiles). C.7 now only needs to
  delete the loop_engine/runtime/execute_orchestrator PRODUCTION code + default.py.
- **C.2 GROUNDING + PLACEMENT FORK (this turn — needs user steer before editing).** The 16
  remaining `__*__` arms live in `execute_orchestrator`'s match (`orchestrator.rs:640-752`),
  alongside the 8 C.1 `host.*` arms (`:763-811`) which already reuse the same Rust handlers.
  Step-27 classification of the 16: RETIRE 8 (`__llm_complete__`, `__emit_event__`,
  `__save_checkpoint__`, `__transition_to__`, `__check_budget__`, `__log_budget_warning__`,
  `__get_actions__`, `__record_skill_usage__`) + DROP 2 (`__retrieve_docs__`,
  `__get_reduction_rules__`) = delete arm + handler; KEEP 6 (`__check_signals__`,
  `__list_skills__`, `__regex_match__`, `__validate_component__`, `__fetch_component__`,
  `__resolve_component_by_name__`) = delete the `__x__` arm (redundant — the C.1 `host.x`
  arm already calls the same handler) but KEEP the handler. Fork: C.7 text says "Delete
  `execute_orchestrator`" (so C.2 arm work there would be wasted / moved to the C.6 driver),
  BUT portion-101 placed the C.1 `host.*` arms IN `execute_orchestrator` as "the future C.6
  driver, plan-correct". Caller facts: `execute_orchestrator` has ONE caller
  (`loop_engine.rs:476` = `ExecutionLoop::run`); `loop_engine`/`ExecutionLoop` is NOT
  referenced in `brassclaw_agent_loop` (agent-loop = production driver, does NOT use Model-A
  path); `CLAUDE.md:496` states `ThreadManager → ExecutionLoop → execute_orchestrator` "was
  Model-A and is retired". So the Model-A path is dormant in production (still compiles via
  `runtime::manager.rs:411` ThreadManager + `scripting.rs:2053` child-ExecutionLoop spawn).
  → ASK USER: (α) `execute_orchestrator` IS the future C.6 driver (portion-101 right): C.2
  deletes RETIRED/DROPPED/KEEP-redundant `__*__` arms + RETIRED/DROPPED handlers in place now;
  C.7 only deletes `default.py` + Model-A callers (loop_engine/runtime/ThreadManager/
  ExecutionLoop), NOT `execute_orchestrator`; correct C.7's stale "delete execute_orchestrator"
  text. OR (β) `execute_orchestrator` IS deleted in C.7 (C.7 text right): C.2 does NOT touch
  `execute_orchestrator` arms — only authors the 3 Recipes + registers the 8 `host.*` tool
  rows; arm reclassification + the C.1 `host.*` arms move into the NEW C.6 driver fn; correct
  portion-101's placement note.
- **C.2 FORK — FINAL-DESIGN SYNTHESIS (this turn, per user "ask again with more info").**
  Authoritative = CLAUDE.md:244-275 (Orchestrator/Executioner locked 2026-09-02). It says the
  `__host_call__` 23-arm **match** "is retired into this registry" (the `host.*` first-class
  callables) — i.e. the **match** retires, NOT necessarily the whole `execute_orchestrator` fn.
  But the C subplan `:86-87` (Retire/rework, written in the same reframe) lists
  `execute_orchestrator`/`ExecutionLoop`/`ThreadManager`/`runtime` as "dead test-only code;
  **delete**". C.6 = replace agent-loop stages with "one cross-turn persistent Monty session
  (D-C1) running the basic-mode orchestrator". REACHABILITY: the C.1 `host.*` arms + `host`
  NameLookup injection live ONLY in `execute_orchestrator`'s body; the H.12 production path
  (`execute_tier_zero_channel` → `execute_code`) does NOT inject `host` (its NameLookup →
  `Undefined`), so the C.1 arms are reachable ONLY via `execute_orchestrator` (Model-A, dormant).
  So: (α) `execute_orchestrator` skeleton STAYS → becomes the C.6 cross-turn-persistent driver;
  its `__host_call__` match retires into the `host.*` registry (C.1+C.2); C.7 deletes only
  `default.py` + Model-A CALLERS (loop_engine/ExecutionLoop/ThreadManager/runtime); corrects C
  subplan `:86-87` "delete execute_orchestrator" as stale. (β) `execute_orchestrator` IS deleted
  in C.7 (C subplan `:86-87` right); C.2 does NOT touch its arms; the `host.*` registry dispatch
  + arm reclassification move into the NEW C.6 driver fn; C.2 now only authors the 3 Recipes +
  registers the 8 `host.*` tool catalogue rows (data, no Rust); corrects portion-101 placement.
  **Re-asked user with this synthesis.**
- **C.2 PLACEMENT FORK RESOLVED = β (user-locked this turn).** `execute_orchestrator` IS deleted
  in C.7 (C subplan `:86-87` affirmed). C.2 does NOT touch its arms. C.2 = **spec + seed (data
  only, no Rust)**: build an idempotent boot seed `seed_builtin_host_components` that inserts the
  Step 27 component stacks (8 `host.*` tools × 5 components + 3 Recipes + 1 `builtin-host`
  ExtensionCatalogue) into the DB at startup. The C.1 `host.*` arms + `host` namespace injection
  currently in `execute_orchestrator` are **temporarily placed** (it's the only Monty-driver fn
  with a FunctionCall match today) and **MOVE to the NEW C.6 cross-turn-persistent driver fn**
  when built; they're dormant now (execute_orchestrator is Model-A, not reached by the agent-loop).
  Portion-101's "arms in execute_orchestrator = future C.6 driver" note is STALE → corrected to
  "temporary placement, moves in C.6." Scope magnitude: ~45 component rows across 6 class tables
  (0/1/13/21/22/23) + ~900 lines of Step 27 spec to encode → multi-turn → nested subplan written
  (`docs/agents-v3/subplan_problem_stepC2_builtin_seed_of_saved_plan_to_v3.md`). 27.6.1
  `pc-host-execute-parallel` in the spec is STALE (user retired `__execute_actions_parallel__`
  entirely in portion 102/103) → correct to RETIRED, do NOT seed.
- **C.2 SLICE 0 — MECHANISM GROUNDING (this turn, read-only).** Read the FULL Step 27 spec
  (`builtin_stuff_v3.md:12439-13449`): 8 net-new `host.*` Tool rows (cl 0) + their ToolSkills
  (cl 13) + PythonCode (cl 22) + leaf Skills (cl 1) + 6 internal Recipes (cl 21) [resolve-intent,
  compose-and-run-orchestrator, post-reply, save-history, assemble-prior-knowledge, non-match-llm-answer]
  + 1 `builtin-host` catalogue (cl 23) + 1 `pc-host-execute-parallel` helper (STALE→drop). Storage
  map CONFIRMED: cl 0 → `reborn_tools` (V030; cols name/description/param_schema/param_template/
  effect_type/preconditions/error_handling/consumer_tags/source/validation_status; NOT in the V061
  components registry → `class_code_to_table(0)==None`, no retrieval, but the table EXISTS); cl 1 →
  `reborn_skills` (`DbSkillStore::insert`, brassclaw_skills/src/db_store.rs:416); cl 13 →
  `reborn_tool_skills` (V037); cl 21 → `reborn_recipes` (`PgRecipeStore::insert`+`NewPgRecipe`,
  pg_recipe_store.rs:281); cl 22 → `reborn_python_code` (`NewPgPythonCode`+`insert`,
  pg_python_code_store.rs:140/228); cl 23 → `reborn_extension_catalogues`
  (`PgExtensionCatalogueStore::insert`+`NewPgExtensionCatalogue`, pg_extension_catalogue_store.rs:255).
  **Validated-status bypass = direct insert with `validation_status='validated'`** (confirmed: every
  class table has `'validated'` in its CHECK enum; tests insert rows with `'validated'` directly,
  e.g. fetch_for_turn.rs:226 — no `update_validation_status` call needed for builtins). **Boot wiring
  point = `webui.rs:135-149`** (`#[cfg(all(root-llm-provider,postgres))]` block has `services.pg_pool`;
  the host-components seed only needs `postgres` → its own `#[cfg(feature="postgres")] if let Some(pool)`
  block alongside, `seed_builtin_host_components(pool, tenant_id)`). **INSERT-API GAP:** cl 1/21/22/23
  have typed `New*`+insert store fns; cl 0 `reborn_tools` is READ-ONLY (`DbToolSource::
  fetch_tool_names`, skills-db gated — NO insert fn) and cl 13 `reborn_tool_skills` has NO production
  insert (only test raw-SQL); `component_import.rs` inserts into NEITHER (no reusable helper). → FORK
  for the seed's cl 0/13 inserts: (A) raw SQL `INSERT ... ON CONFLICT (scope,name) DO NOTHING` inside
  the seed fn (matches the test pattern; leanest; no new store module) OR (B) create `pg_tool_store.rs`
  + `pg_tool_skill_store.rs` with `NewPgTool`/`NewPgToolSkill` insert structs (idiomatic, mirrors
  `NewPgRecipe`, but +2 store modules for a one-off seed). User steer pending. Also: 27.6.1 + the 27.11
  catalogue (line 13392 + child_component_ids 13427) must drop `pc-host-execute-parallel` (STALE).
- **C.2 INSERT-API FORK RESOLVED = B (user-locked).** Create two new store modules
  `pg_tool_store.rs` (cl 0) + `pg_tool_skill_store.rs` (cl 13) with `NewPgTool`/`NewPgToolSkill`
  insert structs mirroring `NewPgRecipe`/`NewPgPythonCode` (idiomatic, reusable).
- **C.2 BUILTIN-SCOPE FORK RESOLVED = B (user-locked this turn).** Retrieval is strictly
  per-(tenant,user,agent,project) (`fetch_for_turn` + `DbToolSource::fetch_tool_names`); a
  per-scope seed is invisible to other scopes. User locked **global builtins in retrieval NOW**:
  `fetch_for_turn` + `DbToolSource::fetch_tool_names` UNION `source='system' AND
  validation_status='validated'` rows **tenant-anchored** (keep `tenant_id=$1`; drop
  user/agent/project predicates for system rows; preserve consumer-tag + validator-tag filters).
  Seed rows carry a marker scope (tenant=runtime tenant, user=`SYSTEM_RESERVED_ID`=`\x1fSYSTEM\x1f`,
  agent=runtime agent, project=`system`). This expands C.2 beyond "data-only" → adds (1a) a
  migration + (1b) the retrieval UNION. `TurnScope` model confirmed (`brassclaw_turns::scope`):
  tenant_id required; agent_id/project_id Option; user_id from actor/explicit-owner else
  `SYSTEM_RESERVED_ID`; `build_component_scope` (retrieval_lookup_impl.rs:113) is the live
  agent-loop retrieval scope (agent falls back to `"default"`, project to `""`).
- **C.2 SLICE 1a — V066 MIGRATION (DONE this turn).** `source='system'` CHECK audit: allowed in
  `reborn_python_code` (V052) + `reborn_extension_catalogues` (V053); `reborn_tool_skills` (V037)
  + `reborn_recipes` (V033) have NO CHECK (any value ok); `reborn_tools` (V030) + `reborn_skills`
  (V027) + `reborn_actions` (V029) FORBID 'system'. The "V057" referenced in V052/V053 comments
  was NEVER WRITTEN. Wrote `V066__allow_system_source_on_tools_and_skills.sql`: DROP+ADD CONSTRAINT
  `reborn_tools_source_check` / `reborn_skills_source_check` widening the CHECK to include 'system'.
  Only the two tables C.2 seeds into (cl 0 + cl 1) altered; `reborn_actions` left alone (C.2 seeds
  no actions). refinery `embed_migrations!("migrations")` auto-discovers the file (no manifest);
  `cargo check -p brassclaw_pg` GREEN (embed verified). C.2 slices renumbered: 1a=V066 (done), 1b=
  retrieval UNION, 1c=two store modules, 1d=seed fn skeleton + `builtin-host` catalogue + boot
  wiring, 2–12=the 8 tool stacks + 3 recipes, 13=final verify. No live PG locally (Docker/
  testcontainers SKIP) → migration apply + seed insert verified in CI/user env, not locally.
- **C.2 SLICE 1b — RETRIEVAL UNION (DONE this turn).** `fetch_for_turn`
  (retrieval_source.rs:~414) — all 14 sub-selects (skills/extensions_unified/actions/
  specs/tool_skills/plans/summaries/docus/lessons/issues/notes/recipes/python_code/
  extension_catalogues) WHERE rewritten (single `replace_all` — the 4-line WHERE was
  identical across all 14): keep `tenant_id=$1 AND validation_status='validated' AND
  '05:validator'!=ALL(consumer_tags) AND $5=ANY(consumer_tags)`, then
  `AND ( (user_id=$2 AND agent_id=$3 AND project_id=$4) OR source='system' )` → system
  rows tenant-global, exact-scope rows unchanged. `DbToolSource::fetch_tool_names`
  (db_tool_source.rs:52) — same union for class-0 tool discovery. All 14 tables +
  reborn_tools confirmed to have a `source` column. Both fns are
  `#[cfg(feature="skills-db")]`-gated → only skills-db config compiles them. Security:
  tenant_id anchoring preserved (no cross-tenant leak); validator-tag + consumer-tag
  filters still apply to system rows; `source='system'` set only by the seed fn (stores
  default to 'authored'/'migrated'). **Verified green both configs:** clippy
  `--all-targets -D warnings` (default + skills-db) + `cargo test --lib` (default 545 /
  skills-db 556 passed, 0 failed). No live PG locally → query execution verified in CI.
- **C.2 SLICE 1c — TWO STORE MODULES (DONE this turn).** Insert-API fork = B (user-locked):
  two new seed/CRUD-side store modules mirroring the lean-insert pattern of `pg_recipe_store`
  / `pg_python_code_store` (retrieval-side projection stays in `db_tool_source.rs` /
  `retrieval_source.rs`). Added `lib.rs` mod decls: `#[cfg(feature="postgres")]
  pub(crate) mod pg_tool_skill_store;` + `pg_tool_store;` (after `pg_recipe_store`). Both
  modules carry `#![allow(dead_code)]` + `#![forbid(unsafe_code)]` (insert/lookup exercised
  by the boot seed in slice 1d; full CRUD later if a non-seed authoring path needs it).
  `pg_tool_store.rs` (cl 0): `NewPgTool` (scope-4 + name/description + param_schema/
  param_template(Option<Value>) + effect_type + preconditions/error_handling(Option<String>)
  + consumer_tags(Vec<String>) + source + validation_status); `PgToolStore::insert` sets 14
  cols, `ON CONFLICT (tenant_id,user_id,agent_id,project_id,name) DO NOTHING RETURNING id` →
  `Option<Uuid>` (idempotent); `get_id_by_name` → `Option<Uuid>` (recover existing id on
  re-seed). class_code(0)/prompt_uid(seq)/validation_errors('{}') via DDL defaults.
  `pg_tool_skill_store.rs` (cl 13): `NewPgToolSkill` (scope-4 + name/description/content +
  prior_knowledge_content(Option<String>) + override_prompt_creation(bool) +
  tool_name(Option<String>) + param_schema/param_template(Option<Value>) + consumer_tags +
  intent_examples(Option<Value>) + source + validation_status); `insert` sets 16 cols, same
  ON CONFLICT idempotent pattern; `get_id_by_name`. class_code(13)/prompt_uid(seq)/
  tier('seedling')/scoring(0)/validation_errors('{}') via DDL defaults. **Verified green
  both configs:** clippy `-p brassclaw_reborn_composition --all-targets -D warnings`
  (default + `--features skills-db`), scoped `cargo clean -p brassclaw_reborn_composition`
  first (disk 95%/10Gi). Next: slice 1d = `seed_builtin_host_components` skeleton + the
  class-23 `builtin-host` catalogue row + boot wiring in `webui.rs:143` block.
- **C.2 SLICE 1d — SEED FN SKELETON + `builtin-host` CATALOGUE + BOOT WIRING (DONE this turn).**
  New module `seed_builtin_host.rs` (`#[cfg(feature="postgres")]`, `#![allow(dead_code)]` +
  `#![forbid(unsafe_code)]`) + `lib.rs` mod decl after `secrets_master`. `seed_builtin_host_
  components(pool: Arc<PgPool>, tenant_id: &str) -> Result<(), SeedBuiltinHostError>`:
  idempotent — `PgExtensionCatalogueStore::get_by_name` skip-if-exists; else `insert` a class-23
  `builtin-host` row (empty `child_component_ids`, filled incrementally in slices 2–12) then
  `update_validation_status("validated")` to bypass Q1 pending. Marker scope = (tenant=runtime,
  user=`SYSTEM_RESERVED_ID`=`\x1fSYSTEM\x1f` via `brassclaw_host_api::SYSTEM_RESERVED_ID`,
  agent=`"default"` [aligns with `build_component_scope` fallback], project=`"system"`); retrieval
  UNION is agnostic on user/agent/project for `source='system'` rows so the marker is just the
  stable storage key. `consumer_tags=["02:orchestrator"]` (NO `05:validator` — builtins skip Q1 +
  graduate directly to validated → SEC-01 filter surfaces them immediately). `source="system"`.
  Boot wiring in `webui.rs` (new `#[cfg(feature="postgres")]` block right after the
  `seed_builtin_providers` block, before the safety-config wiring): grabs `services.pg_pool` +
  `runtime.webui_tenant_id()`, calls the seed, logs a warn on failure (non-fatal — mirrors the
  provider-seed pattern). Only needs `postgres` (independent of `root-llm-provider`). **Verified
  green both configs:** clippy `-p brassclaw_reborn_composition --all-targets -D warnings`
  (default + `--features skills-db`), scoped `cargo clean -p` first. Next: slices 2–12 = the 8
  `host.*` tool 5-component stacks (27.1/27.2/27.3/27.7.2/27.7.3/27.7.4/27.9.1/27.10.3) + 3 Recipes
  (27.4/27.10.1/27.10.2), each inserted via the new stores + appended to
  `builtin-host.child_component_ids`.
- **C.2 SLICES-2-12 FORK LOCKS (user-locked this turn).**
  - **Fork 1 (leaf-skill `05:validator` vs retrieval):** spec 27.1.4/27.2.4 give leaf skills
    `consumer_tags:["02:orchestrator","05:validator"]`, but the slice-1b UNION filter
    `'05:validator' != ALL(consumer_tags)` EXCLUDES any row carrying `05:validator` → validated
    builtin leaf skills would be invisible. A literal rename of `05:validator`→`05:validation` is
    NOT clean (it's the load-bearing Q1 grey-out tag; renaming would un-grey all pending rows).
    **LOCK = new distinct tag `05:validation`** on validated builtin leaf skills (retrieval excludes
    only `05:validator`, so `05:validation`-tagged leaf skills stay retrievable + keep a
    validation-system marker). Q1 grey-out mechanism untouched.
  - **Fork 2 (class-1 Skill store): LOCK = yes** → new `pg_skill_store.rs`.
  - **Fork 3 (catalogue append-children): LOCK = add the fn** →
    `PgExtensionCatalogueStore::append_child_component_ids`.
  - **Fork 4 (Recipe `steps` JSON shape): LOCK = B** — define the canonical new-architecture
    `steps` shape NOW; the 27.2 `compose_orchestrator` rewrite later implements a splitter for
    exactly that shape. User note: "rust steps are now very different, but need to prepare/handle
    builtin AND dynamically-addable (cdylib) tools" → `rust_steps` bindings are tool-NAME-based so
    they work for builtin (precompiled) + cdylib (dynamically loaded) tools alike.
- **C.2 SLICE 1e — SLICES-2-12 INFRASTRUCTURE (DONE this turn).** Three pieces:
  (1) **Latent-bug fix in `retrieval_source.rs` reborn_skills sub-select:** it referenced
  `prior_knowledge_content` + `override_prompt_creation`, which DO NOT EXIST on `reborn_skills`
  (V027 lacks them; V046 added them to 8 other component tables — specs/tool_skills/plans/
  summaries/docus/lessons/issues/notes — but NOT reborn_skills; no later ALTER adds them). Latent
  because the fn is `#[cfg(feature="skills-db")]` + no live PG locally → never exercised. Fixed to
  `body AS effective_content, false AS override_prompt_creation` (matches the existing comment
  "reborn_skills uses `body` as the content column"). This unblocks fork 1 (leaf-skill retrieval).
  (2) **New `pg_skill_store.rs` (class 1, `reborn_skills`)** + `lib.rs` mod decl (alphabetical,
  after `pg_recipe_store`). `NewPgSkill` = scope-4 + name/description/body + class_code(i16) +
  consumer_tags(Vec<String>) + intent_examples(Value, NOT NULL — seed passes `json!([])`) +
  source + validation_status. `insert` (12 cols, `ON CONFLICT (scope,name) DO NOTHING RETURNING id`
  → `Option<Uuid>`, idempotent) + `get_id_by_name`. Only V027-verified columns written
  (no prior_knowledge_content/override_prompt_creation). `#![allow(dead_code)]`+
  `#![forbid(unsafe_code)]`. `source='system'` allowed via V066.
  (3) **`PgExtensionCatalogueStore::append_child_component_ids(scope,id,&[Uuid])`** — idempotent
  dedup append via `array_agg(DISTINCT x ORDER BY x)` over `unnest(COALESCE(child_component_ids,
  ARRAY[]::uuid[]) || $1::uuid[])`; early-returns on empty. Used by slices 2–12 to register minted
  component ids on the `builtin-host` catalogue row. `&[Uuid]` ToSql compiles (tokio-postgres
  array impl). **Verified green both configs:** clippy `brassclaw_engine --features skills-db` +
  `brassclaw_reborn_composition` (default + `--features skills-db`) `--all-targets -D warnings`,
  incremental (no clean — artifacts cached from slice 1d; disk stable 10Gi). Next: define the
  fork-4 canonical `steps` shape + seed slice 2 (27.1 `host.resolve_intent` 5-component stack).
- **C.2 FORK-4 CANONICAL `steps` SHAPE — USER CONFIRMED.** The Recipe `steps` JSON for all seeded
  stacks: `{ "llm_call_required": <bool>, "tier": <0|1>, "rust_steps": [ { "tool": "<host.* name>",
  "tool_skill": "<ts-* name>" } ], "orchestrator_steps": [ { "python_code": "<pc-* name>" } ] }`.
  `rust_steps` = ToolSkills the host pre-binds into the Monty namespace; `tool` = `host.*` name
  (Rust dispatch for builtin; bound-after-`dlopen` for cdylib) — name-based → works for builtin +
  dynamic tools. Optional `"source":"cdylib"` + `"crate":"<name>"` for dynamic tools. `orchestrator_
  steps` = PythonCode component names Monty runs in order as one continuous program (IBS bakes
  `{{vars.slotN}}`). `llm_call_required`+`tier` = LLM-tier (0=none, 1=Kohai-mediated). `NewPgRecipe.
  step_descriptions` = spec's array; `trigger` = None; `intent_examples` = spec's list. Per-component
  `consumer_tags` (confirmed): Tool `["00:rusty","02:orchestrator"]`; ToolSkill same; PythonCode
  `["01:monty","02:orchestrator"]`; Leaf Skill `["02:orchestrator","05:validation"]` (fork 1);
  Recipe `["02:orchestrator"]`. None carry `05:validator`. All `source:"system"`+
  `validation_status:"validated"`.
- **C.2 SLICE 2 — 27.1 `host.resolve_intent` 5-COMPONENT STACK (DONE + shipped `7a2439b3`).**
  Slice-2 grounding first: verified V030 (`reborn_tools`) + V037 (`reborn_tool_skills`) DDL —
  slice-1c stores set all NOT NULL cols correctly; NO `capability_id` col on reborn_tools (spec's
  `capability_id` = `name`); NO `preconditions`/`error_handling`/`category` cols on reborn_tool_skills
  (spec lists them but the store rightly omits — V037 has `preconditions`/`error_handling`? NO: V037
  has no such cols; the store's NewPgToolSkill has no preconditions/error_handling/category ✓).
  `reborn_tool_skills.intent_examples` is nullable JSONB (Option<Value> OK ✓). Name regexes verified:
  tools allow dots (`host.resolve_intent` ✓); tool_skills/skills/recipes use `^[a-z0-9]([a-z0-9-]*[a-
  z0-9])?$` (hyphens ✓); python_code name = length-only (no regex). `reborn_skills.intent_examples`
  = JSONB NOT NULL DEFAULT '[]' (V027:67) → NewPgSkill models `Value` (seed passes `json!([])` ✓).
  `reborn_recipes.intent_examples` nullable (V033:86) → Option<Value> ✓. `reborn_python_code.
  intent_examples` nullable (V052:43) → Option<Value> ✓. Existing `pg_python_code_store::insert`
  (returns Uuid, query_one, NO ON CONFLICT) + `pg_recipe_store::insert` (returns Uuid, NO ON
  CONFLICT) are NOT idempotent — both have `get_by_name` → seed uses get-then-insert for those two;
  slice-1c stores (tool/tool_skill/skill) use ON-CONFLICT-insert → get_id_by_name. Refactored
  `seed_builtin_host.rs`: added `HostStores` facade (5 stores + catalogue, one pool, tenant stored) +
  per-component `upsert_*` helpers (tool/tool_skill/skill = ON-CONFLICT-then-get_id_by_name;
  python_code/recipe = get_by_name-then-insert) + a local `map` closure per helper typed to the
  concrete store error (avoids generic-fn map_err ambiguity + clippy redundant_closure). Main fn
  restructured: get-or-insert catalogue → `cat_id`; `let mut child_ids` + `extend(seed_host_resolve_
  intent)`; append_child_component_ids(cat_id, &child_ids). `seed_host_resolve_intent` (5 components,
  ~175 lines, `#[allow(clippy::too_many_lines)]` per repo convention) returns `Vec<Uuid>` in
  [tool,tool_skill,python_code,skill,recipe] order. Recipe `steps` = fork-4 canonical shape; `tier`:0;
  `llm_call_required`:false. Doc-comment continuation lines used 8 spaces → clippy
  `doc_overindented_list_items` fired → fixed to 2 spaces. **Verified green both configs:** clippy
  `-p brassclaw_reborn_composition --all-targets -D warnings` (default + `--features skills-db`),
  incremental (disk 79%/40Gi). Next: slice 3 = 27.2 `host.compose_orchestrator` 5-component stack
  (the compose rewrite is separate Rust work; C.2 β = data-only seed of its component rows).
- **C.2 SLICE 3 — 27.2 `host.compose_orchestrator` 5-COMPONENT STACK (DONE + shipped `b439d3d7`).**
  Fork A (user-locked): the spec's recipe `orchestrator_steps` lists a 2nd `<composed-program-
  placeholder>` (the program returned at runtime by compose_orchestrator, not a stored component) →
  seed ONLY the real component `[{python_code: "pc-host-compose-orchestrator"}]`; the composed
  program is run at runtime by the C.5 basic-mode script (not a static step); `step_descriptions`
  keeps both the compose (step 0) + run (step 1) steps as docs. Recipe name =
  `host-compose-and-run-orchestrator`; `rust_steps`=[{tool: host.compose_orchestrator, tool_skill:
  ts-host-compose-orchestrator}]; tier 0; llm_call_required false; intent_examples=["(internal
  Matching-Mode driver — not user-routed)"]. Tool effect_type `read`; param_schema {component_id
  (string, required), class_code (integer)}; preconditions + error_handling seeded (Some). Leaf
  skill `05:validation` (fork 1). Added `seed_host_compose_orchestrator` (~180 lines,
  `#[allow(clippy::too_many_lines)]`) wired into the main fn after resolve_intent. **Verified green
  both configs:** clippy `-p brassclaw_reborn_composition --all-targets -D warnings` (default +
  `--features skills-db`), incremental (~10s each). Next: slice 4 = 27.3 `host.post_reply`
  (effect_type `write`; spec already read lines 12748-12810).
- **C.2 SLICE 4 — 27.3 `host.post_reply` 5-COMPONENT STACK (DONE + shipped).** The single
  end-of-turn emit for both Matching- and Non-Matching-Mode. Tool effect_type `write`; param_schema
  {answer (string, required)}; preconditions "Active chat session." + error_handling "Post failure →
  raise; caller retries." (both Some). ToolSkill ts-host-post-reply; PythonCode pc-host-post-reply
  (`host.post_reply(answer="{{vars.slot0}}")`); leaf skill skill-host-post-reply (05:validation);
  Recipe host-post-reply (tier 0, llm_call_required false; rust_steps=[{tool: host.post_reply,
  tool_skill: ts-host-post-reply}]; orchestrator_steps=[{python_code: pc-host-post-reply}];
  step_descriptions=[{step 0, post_reply}]; intent_examples=["(internal end-of-turn emit — not
  user-routed)"]). Added `seed_host_post_reply` (~165 lines, `#[allow(clippy::too_many_lines)]`)
  wired after compose_orchestrator. NOTE: the C.1 Rust dispatch arm for host.post_reply shipped in
  portion 102 (`a6bdbd03`) — C.2 is the DB-seed of the 5 component rows (distinct). **Verified green
  both configs.** Slice map reminder: 2=27.1, 3=27.2, 4=27.3, 5=27.7.2, 6=27.7.3, 7=27.7.4,
  8=27.9.1, 9=27.10.3, 10=27.4 (save-history: 2 components, reuses builtin.memory_write), 11=27.10.1,
  12=27.10.2.
- **C.2 SLICE 5 — 27.7.2 `host.fetch_component` 4-COMPONENT LEAF-TOOL STACK (DONE + shipped).** Key
  discovery: 27.7.2/7.3/7.4 are **4-component stacks** (Tool + ToolSkill + PythonCode + leaf Skill —
  NO Recipe; they're leaf tools called by other recipes' `rust_steps` by name, not top-level recipes).
  `seed_host_fetch_component` returns `Vec<Uuid>` in `[tool,tool_skill,python_code,skill]` order (4,
  not 5). Tool `host.fetch_component` effect_type `read`; param_schema {uuid (string,required),
  class_code (integer,required)}; preconditions "skills-db pool wired (returns null without it)." +
  error_handling "Missing/invalid/absent → null; never raises." (both Some). ToolSkill
  ts-host-fetch-component (tool_name Some); PythonCode pc-host-fetch-component
  (`host.fetch_component(uuid="{{vars.slot0}}", class_code={{vars.slot1}})`); leaf skill
  skill-host-fetch-component (05:validation, class_code 1, intent_examples json!([])). All 4 components
  `source:"system"` + `validation_status:"validated"`. Tool+ToolSkill `["00:rusty","02:orchestrator"]`
  (discoverable); PythonCode `["01:monty","02:orchestrator"]`; leaf skill `["02:orchestrator",
  "05:validation"]`. Wired into the main fn after post_reply via `child_ids.extend(seed_host_fetch_
  component(&stores).await?)`. Field-set verified identical to the shipped post_reply fn (same store
  structs). NOTE recorded earlier: 27.7.4 `validate_component` Tool KEEPS `05:validator` (intentional
  grey-out from the LLM tool list — bindable by name via `rust_steps`; by-name compose keys on
  `validation_status='validated'`, NOT the consumer-tag grey-out) — that's slice 7. **Verified green
  both configs:** clippy `-p brassclaw_reborn_composition --all-targets -D warnings` (default +
  `--features skills-db`), incremental (disk 82%/35Gi, no clean needed).
- **C.2 SLICE 6 — 27.7.3 `host.resolve_component_by_name` 4-COMPONENT LEAF-TOOL STACK (DONE + shipped).**
  The §0.9 Option B fallback (call_action holds a step NAME, not a UUID) — structurally a near-clone
  of slice 5 with `name` replacing `uuid`. Tool `host.resolve_component_by_name` (read); param_schema
  {name (string,required), class_code (integer,required)}; preconditions "skills-db pool wired
  (returns null without it)." + error_handling "Missing/invalid/absent → null; never raises." (both
  Some). ToolSkill ts-host-resolve-component-by-name (tool_name Some); PythonCode pc-host-resolve-
  component-by-name (`host.resolve_component_by_name(name="{{vars.slot0}}", class_code={{vars.slot1}})`);
  leaf skill skill-host-resolve-component-by-name (05:validation, class_code 1, intent_examples
  json!([])). All source=system + validated. Tool+ToolSkill `["00:rusty","02:orchestrator"]`;
  PythonCode `["01:monty","02:orchestrator"]`; leaf skill `["02:orchestrator","05:validation"]`.
  `seed_host_resolve_component_by_name` returns 4 ids, wired after fetch_component. param_template
  stored stringified (`{{class_code}}` as a string placeholder — the spec's bare `{{class_code}}` is
  a template literal not valid JSONB, so the seed stores the storable stringified form, matching the
  shipped slice-5/post_reply precedent). **Verified green both configs** (incremental). Next: slice 7
  = 27.7.4 `host.validate_component` (4-component leaf-tool stack; effect_type `write`; Tool KEEPS
  `05:validator` consumer_tag — the intentional LLM-tool-list grey-out, bindable by name via
  rust_steps).
- **C.2 SLICE 7 — 27.7.4 `host.validate_component` 4-COMPONENT LEAF-TOOL STACK (DONE + shipped).** The
  kohai/sempai → Q1 pending queue intercept. Tool `host.validate_component` effect_type `write`;
  param_schema `{title (string,req), content (string,req), doc_type (string, opt:
  skill|recipe|tool_skill|lesson|spec|plan|note), metadata (object, opt)}`; param_template
  `{"title":"","content":"","doc_type":"note","metadata":{}}`; preconditions "Store wired." +
  error_handling "Empty payload → `{queued:false,reason:'empty payload'}`; no store →
  `{queued:false,reason:'no_store'}`." (both Some). **Tool consumer_tags =
  `["00:rusty","02:orchestrator","05:validator"]` — KEEPS `05:validator`** (the only seeded host.*
  Tool that does): greyed OUT of the LLM tool list via `NOT ('05:validator'=ANY(consumer_tags))`
  because validate_component is a kohai/sempai-path tool not advertised to the LLM, yet bindable BY
  NAME via a recipe's `rust_steps` (by-name compose keys on `validation_status='validated'`, NOT the
  consumer-tag grey-out — the two mechanisms are orthogonal). ToolSkill ts-host-validate-component
  `["00:rusty","02:orchestrator"]` (no `05:validator` — only the Tool row carries it); PythonCode
  pc-host-validate-component (`res = host.validate_component(title=…, content=…, doc_type=…,
  metadata={{vars.slot3}})`); leaf skill skill-host-validate-component (05:validation, class_code 1).
  All source=system + validated. `seed_host_validate_component` returns 4 ids, wired after
  resolve_component_by_name. This completes the 27.7 component-store host-call trio (fetch_component /
  resolve_component_by_name / validate_component). **Verified green both configs** (incremental).
  Next: slice 8 = 27.9.1 `host.check_signals` (4-component leaf-tool stack; effect_type `read`; the
  ONLY surviving VM-control verb — stop/suspend/inject poll).
- **C.2 SLICE 8 — 27.9.1 `host.check_signals` 4-COMPONENT LEAF-TOOL STACK (DONE + shipped).** The
  ONLY surviving VM-control verb (the five others — emit_event, save_checkpoint, transition_to,
  check_budget, log_budget_warning — RETIRED Q-D because the Orchestrator owns its own thread/run
  state; external stop/suspend/inject arrive asynchronously from outside the Orchestrator's step
  sequence, so a poll verb is genuinely needed). Tool `host.check_signals` effect_type `read`;
  param_schema `{"type":"object","properties":{},"required":[]}` (no params); param_template `{}`;
  preconditions "Signal receiver wired." + error_handling "No signal → None; never raises." (both
  Some); consumer_tags `["00:rusty","02:orchestrator"]`. ToolSkill ts-host-check-signals (tool_name
  Some, param_schema `[]`, param_template `{}`); PythonCode pc-host-check-signals
  (`sig = host.check_signals()`); leaf skill skill-host-check-signals (05:validation, class_code 1,
  body: on 'stop' halt, on {inject: msg} fold+continue, on None proceed). All source=system +
  validated. `seed_host_check_signals` returns 4 ids, wired after validate_component. **Verified
  green both configs** (incremental). Next: slice 9 = 27.10.3 `host.kohai_complete` (the LAST
  net-new host.* Tool — Kohai-mediated LLM completion; 5-component stack incl. a Recipe). This is
  the LLM surface: Rust↔LLM never communicate directly; the Orchestrator composes the prompt +
  prefix-placeholder → Kohai saves → optional Sempai optimize → Kohai adds provider prefix → Kohai
  calls first_party_tools/http → Kohai saves answer → answer back to Orchestrator. Need to read the
  27.10 + 27.10.3 spec block next.
- **C.2 SLICE 9 — 27.10.3 `host.kohai_complete` 4-COMPONENT LEAF-TOOL STACK (DONE + committed locally).**
  Spec read: 27.10.3 is a **4-component leaf-tool stack** (Tool + ToolSkill + PythonCode + leaf Skill
  — NO Recipe; the Recipe that composes it is 27.10.2 `host-non-match-llm-answer`, seeded in slice 12).
  Corrects the earlier "5-component" guess — the spec lists no Recipe for 27.10.3. This is the **8th +
  LAST net-new `host.*` Tool** (resolve_intent, compose_orchestrator, post_reply, fetch_component,
  resolve_component_by_name, validate_component, check_signals, kohai_complete = 8 ✓). Tool
  `host.kohai_complete` effect_type `write`; param_schema {prompt (object,req)}; param_template
  `{"prompt":{}}`; preconditions "Interceptor (Kohai) ingress wired; provider-LLM prefix chunk
  precompiled for the placeholder." + error_handling "Provider/HTTP failure → raises; Orchestrator
  catches and surfaces via post_reply." (both Some); consumer_tags `["00:rusty","02:orchestrator"]`.
  ToolSkill ts-host-kohai-complete (tool_name Some, param_template stringified `{"prompt":"{{prompt}}"}`).
  PythonCode pc-host-kohai-complete (`answer = host.kohai_complete(prompt=prompt)` — `prompt` is the
  in-scope var holding the prior assembler step's result; Option 2 = one continuous program, no slot
  re-binding needed). Leaf skill skill-host-kohai-complete (05:validation, class_code 1). All
  source=system + validated. `seed_host_kohai_complete` returns 4 ids, wired after check_signals.
  Wraps the existing `brassclaw_interceptor` ingress — wiring only, no new logic (like resolve_intent
  wires the existing intent system). **Verified green both configs** (incremental). This COMPLETES all
  8 net-new host.* Tools. Remaining = the 3 Recipe-only components (slice 10 = 27.4 host-save-history,
  slice 11 = 27.10.1 host-assemble-prior-knowledge, slice 12 = 27.10.2 host-non-match-llm-answer).
  NOTE: push of slice 8 (`6253bf56`) + slice 9 is pending — DNS SERVFAIL on github.com; will
  batch-push when network recovers.
- **C.2 SLICE 9 PUSH + DNS RECOVERY.** DNS recovered mid-turn; slice 8 (`6253bf56`) + slice 9
  (`e6e65da5`) both pushed (`939a740a..e6e65da5 main -> main`).
- **C.2 SLICE 10 — 27.4 `host-save-history` RECIPE OVER builtin.memory_write (DONE + clippy green,
  commit/push pending).** **Spec-inconsistency fork surfaced + user-locked B:** the 27.4 Recipe
  references `pc-memory-write` in orchestrator_steps (reusing Step 11's builtin.memory_write), but
  Step 11 actually names that PythonCode `pc-exec-memory-write` (line 4633) — and `pc-memory-write` is
  NEVER defined. Worse, `pc-exec-memory-write` calls the now-RETIRED `__execute_action__` (stale under
  the new first-class-callable arch). **User locked B:** seed a NEW `pc-memory-write` PythonCode
  (new-arch first-class callable to the memory_write tool) + reference it → slice 10 = **3
  components** (pc-host-history-format + pc-memory-write + Recipe host-save-history), not 2.
  `seed_host_save_history` returns 3 ids. (1) pc-host-history-format (class 22): pure-logic formatter
  producing `body` (a `## Turn summary` doc) from slot0-4 (user_input/answer/mode/matched_component/
  timestamp). **Multi-line indented Python → raw string `r###"..."###`** (NOT `\`-continuation, which
  strips leading whitespace and would collapse the Python dict/for-loop indentation); raw string
  preserves `\n` as backslash-n (correct for Python source) + literal indentation. (2) pc-memory-write
  (class 22, NEW): `host.memory_write(content=body, target="daily_log")` — `body` is the in-scope var
  from the prior step (Option 2 = one continuous program); the memory_write tool is pre-bound into the
  host namespace by the Recipe's rust_steps. (3) Recipe host-save-history (tier 0, llm_call_required
  false): rust_steps `[{tool:"memory_write", tool_skill:"ts-memory-write"}]` (the builtin tool NAME
  `memory_write` per Step 11 line 4572, capability `builtin.memory_write`); orchestrator_steps
  `[{python_code:"pc-host-history-format"},{python_code:"pc-memory-write"}]`; step_descriptions
  [format, memory_write]; intent_examples ["(internal end-of-turn history save — not user-routed)"].
  Both PythonCode `["01:monty","02:orchestrator"]`; Recipe `["02:orchestrator"]`. All source=system +
  validated. **Open C.5/C.6 resolution point noted:** the exact callable key for a BOUND BUILTIN tool
  (`host.memory_write` vs `builtin.memory_write` vs `memory_write`) + whether dispatch resolves by
  registry-name (not just host.* arms) is a splitter/dispatch concern, NOT a C.2 data-seed concern —
  the seed stores the component row; runtime wiring is C.6. **Verified green both configs** (incremental).
  Next: slice 11 = 27.10.1 `host-assemble-prior-knowledge` (fallback Recipe, tier 1, rust_steps `[]`,
  one PythonCode formatter pc-host-fallback-prior-knowledge — no tool bindings, no retrieval verbs).
- **C.2 SLICE 11 — 27.10.1 `host-assemble-prior-knowledge` FALLBACK RECIPE (DONE + clippy green,
  commit/push pending).** **Phantom-callable fork surfaced + user-answered:** the spec's formatter
  referenced `__now()` for `assembled_at`, but `__now__` is a PHANTOM (grep: exists nowhere; the only
  hit is the spec line itself). The time mechanism is the `builtin.time` tool (Step 14: tool `time`,
  tool_skill `ts-time-now`; the stale `pc-exec-time-now` calls the RETIRED `__execute_action__`).
  User answer: "there is a skill or tool to fetch the time already in the plan" → REUSE the existing
  time tool. So: the spec's `rust_steps: []` is WIDENED to bind the existing `time` tool
  (`[{tool:"time", tool_skill:"ts-time-now"}]`) — time is NOT a "retrieval verb" (retrieve_docs/
  get_reduction_rules are the dropped ones), so this stays faithful to "no retrieval verbs." The
  formatter calls `host.time(operation="now")` as a new-arch first-class callable (NOT the stale
  pc-exec-time-now — consistent with slice 10's `host.memory_write`). Slice 11 = **2 components**:
  (1) pc-host-fallback-prior-knowledge (class 22, raw-string multi-line: `user_query = {{vars.slot0}}`;
  `_now = host.time(operation="now")`; `bundle = {context, user_query, assembled_at: _now}`).
  (2) Recipe host-assemble-prior-knowledge (tier 1, llm_call_required false; rust_steps
  `[{tool:"time",tool_skill:"ts-time-now"}]`; orchestrator_steps `[{python_code:"pc-host-fallback-
  prior-knowledge"}]`; step_descriptions [fallback_context]; intent_examples ["(internal Tier-1
  prior-knowledge fallback — not user-routed)"]). PythonCode `["01:monty","02:orchestrator"]`; Recipe
  `["02:orchestrator"]`. All source=system + validated. `seed_host_assemble_prior_knowledge` returns
  2 ids. **Verified green both configs** (incremental). Next: slice 12 = 27.10.2 `host-non-match-llm-
  answer` (Tier-2 Non-Matching-Mode Recipe; 2 NEW components — pc-host-assemble-non-match-prompt + the
  Recipe; reuses pc-host-kohai-complete already seeded in slice 9; binds host.kohai_complete via
  rust_steps [{tool:"host.kohai_complete", tool_skill:"ts-host-kohai-complete"}]).
- **C.2 SLICE 12 — 27.10.2 `host-non-match-llm-answer` NON-MATCHING-MODE RECIPE (DONE + clippy green,
  commit/push pending).** Tier-2 Recipe (the Non-Matching-Mode LLM routine) = **2 NEW components**
  (NO new Tool — `host.kohai_complete` was seeded in slice 9; the Recipe REUSES it). (1)
  pc-host-assemble-non-match-prompt (class 22, raw-string multi-line assembler — `chat_history` /
  `user_query` / `placeholder` bound from slots 0/1/2; builds `prompt = {chat_history, user_query,
  prefix_placeholder}`; NO host call — Kohai swaps the placeholder for the provider prefix last).
  (2) Recipe host-non-match-llm-answer (tier 2, llm_call_required **true**; rust_steps
  `[{tool:"host.kohai_complete", tool_skill:"ts-host-kohai-complete"}]`; orchestrator_steps
  `[{python_code:"pc-host-assemble-non-match-prompt"}, {python_code:"pc-host-kohai-complete"}]`;
  step_descriptions [assemble_prompt step 0, kohai_complete step 1]; intent_examples ["(internal
  Non-Matching-Mode fallback — not user-routed)"]). The pc-host-kohai-complete row referenced in
  orchestrator_steps is the slice-9-seeded row (`answer = host.kohai_complete(prompt=prompt)` — `prompt`
  is the in-scope var from the prior assembler step; Option 2 = one continuous program). PythonCode
  `["01:monty","02:orchestrator"]`; Recipe `["02:orchestrator"]`. All source=system + validated.
  `seed_host_non_match_llm_answer` returns 2 ids, wired after slice 11. NO `host.llm_complete` —
  Rust↔LLM never talk directly; Kohai does the save / optional-Sempai / provider-prefix /
  first_party_tools/http / save-answer dance. **Verified green both configs** (incremental). This
  COMPLETES all 12 slices (8 host.* Tools × 4-component stacks + 1 5-component compose + 1 5-component
  post_reply + 1 5-component resolve_intent + 3 Recipes). Next: slice 13 = final verify both configs
  (`cargo clippy --all` + `cargo test --lib` + integration assert) + mark C.2 complete → proceed to
  C.3 cdylib dynamic loading.
- **C.2 SLICE 13 — FINAL VERIFICATION + C.2 COMPLETE (DONE + clippy green both configs, commit/push
  pending).** Locally-verifiable gates GREEN: clippy `-p brassclaw_reborn_composition --all-targets
  -D warnings` (default + skills-db) green; `cargo test --lib` → 682 passed / 0 failed. Wrote the
  seed regression test `tests/builtin_host_seed.rs` (the ONLY automated assertion that the seed
  produces correct rows — the boot path swallows seed errors as `tracing::warn!`, so a regression
  would not fail the webui E2E suite). To reach the `pub(crate)` seed fn from the `tests/` tier,
  minimally exposed it: `pub mod seed_builtin_host` + `pub async fn seed_builtin_host_components` +
  `pub enum SeedBuiltinHostError` (private helpers `HostStores`/`seed_host_*`/consts stay hidden).
  The test mirrors `fetch_component.rs`'s self-contained testcontainer harness (Postgres-16, skip
  when Docker unavailable), calls the seed, and asserts: 8 `host.*` Tools, 8 `ts-host-*` ToolSkills,
  12 `pc-host-*` PythonCodes (8 tool handoffs + 4 recipe formatters), 8 `skill-host-*` leaf Skills,
  6 `host-*` Recipes — all `source=system` + `validated` under the marker scope
  `(tenant, SYSTEM_RESERVED_ID="\x1fSYSTEM\x1f", "default", "system")` (NOTE: SYSTEM_RESERVED_ID is
  the text sentinel, NOT a UUID — bound as a SQL param, not a nil-UUID literal); the `builtin-host`
  catalogue row is `validated` + `system` with non-empty `child_component_ids` that all resolve via
  `reborn_components`; + a re-seed proves idempotency (counts unchanged). Compiles green under
  skills-db (`--no-run`); runs + skips cleanly locally (no Docker → early pass). Marked **C.2 DONE**
  in `saved_plan_to_v3.md` (matches the "**B DONE**" style). **C.2 COMPLETE.**
- **C.3 GROUNDING + DESIGN FORKS (user-locked 2026-09-03).** Grounding: the C.1 dispatch is a STATIC
  `match call.function_name` in `orchestrator.rs:756-802` with hardcoded `handle_*` arms for the 8
  precompiled host.* tools; `host.<tool>(...)` compiles to `FunctionCall{function_name, method_call:
  true, args[0]=self}` (the `host` namespace is a frozen empty-attrs Dataclass — `NameLookup` returns
  it; the dispatcher matches the bare tool name skipping args[0]). NO dlopen/libloading infra exists
  anywhere (built fresh in C.3). A sandboxed-subprocess path exists (`brassclaw_host_runtime/src/
  sandbox_process.rs` + `brassclaw_process_sandbox/` docker backend) but is NOT used for cdylib tools
  (see F1). **FORKS LOCKED:**
  - **F1 = A — in-process `libloading` dlopen** (CORRECTED from C: a Q1 component cannot be run at all
    — it's stuck in the queue — so every runnable cdylib tool is already Q2+ validated/trusted; there
    is no "less than Q2+" executable tier, so the sidecar/hybrid branch never fires. Pure in-process
    dlopen; a cdylib segfault does take down the main process, but that's the accepted cost of Q2+
    trust + Matching-Mode security-off).
  - **F2 = A — JSON `extern "C"` ABI** (`extern "C" fn tool_invoke(payload: *const c_char, len: usize,
    out: *mut *mut c_char) -> i32` + a `tool_drop_out`/free); stable across rustc versions, language-
    agnostic, serialization overhead accepted).
  - **F3 = A — new `cdylib_artifact_path` column on `reborn_tools`** (+ V067 migration; nullable TEXT
    — NULL for precompiled built-ins, the cdylib filesystem path for kohai/sempai-minted tools).
  - **F4 = B — dedicated `DynamicToolLoader` service in `brassclaw_host_runtime`** owns the actual
    dlopen/bind/unload mechanics. The user-elaborated invocation path: on intent match the
    Orchestrator sends the intent answer (a component_id) to the composition-mechanism, which fetches
    the component (host.fetch_component / host.resolve_component_by_name), splits its instructions
    into a PYTHON part (the orchestrator program for Monty) + a RUST part, INJECTS the rust part into
    the Rust executioner directly, and that rust part CARRIES the cdylib-tool load directives (which
    tool names → which cdylib_artifact_path to dlopen). The executioner hands those directives to the
    DynamicToolLoader, which dlopens + binds them into the `host` namespace on demand, and unloads
    them at main-process task end.
  **SCOPE DECISION (surfaced for correction):** C.3 delivers the cdylib load/unload PRIMITIVES — the
  `DynamicToolLoader` service (F4=B) + the JSON extern "C" ABI (F2=A) + the `cdylib_artifact_path`
  column+migration (F3=A) + the executioner-side API to accept a "rust part" with cdylib load
  directives + unit tests with a fixture cdylib. The compose_orchestrator HANDLER REWRITE (the
  composition-mechanism that fetches the matched component + splits into python/rust parts + injects
  the rust part with cdylib directives) is DEFERRED to C.5/C.6 where the Matching-Mode driver is
  built — the loader is unit-testable in isolation meanwhile (load a fixture cdylib, call it, unload).
  Subplan doc: `./docs/agents-v3/subproblem_stepC3_cdylib_dynamic_loading.md` (to write).
- **C.3 SLICE 2 — `brassclaw_host_api::cdylib_abi` ABI module (DONE + shipped `81a13375`/slice-1
  grounding then slice-2).** host_api is a CONTRACTS-ONLY crate ("runtime behavior belongs in
  system-service crates"), so the module defines the ABI contract ONLY — symbol names
  (`CDYLIB_TOOL_INVOKE_SYMBOL="brassclaw_tool_invoke"`, `CDYLIB_TOOL_DROP_OUT_SYMBOL=
  "brassclaw_tool_drop_out"`), the `unsafe extern "C"` fn-pointer TYPES (`CdylibToolInvoke =
  unsafe extern "C" fn(*const c_char, usize, *mut *mut c_char, *mut usize) -> i32`,
  `CdylibToolDropOut = unsafe extern "C" fn(*mut c_char, usize)`), serde `CdylibRequest{tool,args}`
  / `CdylibResponse{ok,result,error}` (with `ok()`/`err()` ctors + skip_serializing_if on the
  Option fields), and a `CdylibAbiError` thiserror enum (InvokeReturned/ResponseNotUtf8/
  ResponseInvalidJson/ToolError). The actual `unsafe` FFI invoke CALL is deferred to slice 3
  (the `DynamicToolLoader` in `brassclaw_host_runtime`) — types here, call there, respecting the
  crate boundary. Registered `pub mod cdylib_abi;` + `pub use cdylib_abi::*;` in lib.rs (matches
  the flat re-export pattern; `#![warn(unreachable_pub)]` satisfied). ABI buffer protocol:
  host serializes CdylibRequest→JSON, passes UTF-8 bytes as (payload,payload_len) — cdylib does
  NOT free the request; cdylib allocates *out + writes *out_len, returns 0=ok/non-zero=fail;
  host copies bytes, deserializes CdylibResponse, calls brassclaw_tool_drop_out so the cdylib
  frees its own allocation (callee-allocates/caller-frees-via-provided-destructor). 5 unit tests
  (request round-trip, response ok round-trip + skip-None, response err round-trip, minimal
  response tolerates missing fields, error display carries tool+code). `cargo clippy -p
  brassclaw_host_api --all-targets -- -D warnings` green; `cargo test --lib` → 24 passed / 0
  failed (5 new + 19 prior). Slice 1 = V067 migration only (column defaults NULL, built-ins stay
  NULL, store write/read deferred to the dynamic-tool authoring surface); `cargo check -p
  brassclaw_pg` green (refinery embed_migrations! accepts V067). Commit `81a13375` = grounding +
  slice 1; slice 2 = this commit.
- **C.3 SLICE 3 — `DynamicToolLoader` service in `brassclaw_host_runtime` (DONE + shipped
  `2defb17e`/slice-2 then this slice-3 commit).** Added `libloading = "0.8"` to host_runtime
  deps. New module `dynamic_tool_loader.rs` (private mod + `pub use {CdylibLoadDirective,
  DynamicToolLoader, DynamicToolLoaderError}` from lib.rs). Surface:
  `CdylibLoadDirective{tool_name, artifact_path}` (+ `new` ctor — the composition-mechanism's
  "rust part" hand-off shape); `DynamicToolLoaderError` thiserror enum (Load/SymbolNotFound/
  NotLoaded/RequestSerialization + `Invoke(#[from] CdylibAbiError)`); `DynamicToolLoader` with
  `new`/`load`/`load_directives`/`invoke`/`unload`/`unload_all`/`is_loaded`/`loaded_count`.
  Internals: `LoadedTool{library, invoke_fn, drop_fn}` (private; `library` is `#[allow(dead_code)]`
  — held to keep the dlopen handle open, dropped to unload; never read directly). `load` dlopens
  (`unsafe Library::new` — dlopen runs init code, trusted Q2+ artifact) + binds both ABI symbols
  (`unsafe resolve_symbol::<T: Copy>` copies the fn pointer out of the `Symbol`). `invoke`
  serializes `CdylibRequest`→JSON bytes + calls `unsafe invoke_via_abi` (the FFI driver: calls
  `brassclaw_tool_invoke`, copies the response slice via `from_raw_parts`, frees the cdylib's buffer
  via `brassclaw_tool_drop_out` on every path — success, non-zero code, bad UTF-8, bad JSON — to
  avoid leaks, deserializes `CdylibResponse`, maps `ok:false`→`ToolError`). Single-threaded per turn
  → `&mut` for load/unload, `&self` for invoke/is_loaded, NO lock. Edition 2024
  `unsafe_op_in_unsafe_fn=deny` → every unsafe op wrapped in its own `unsafe {}` with a SAFETY
  comment. `#[derive(Default)]` on the loader (HashMap: Default unconditionally) + `new()->default`
  silences `clippy::new_without_default`. All pub methods are re-exported to the crate root → no
  dead_code/unreachable_pub. Workspace lints: only unreachable_pub/dead_code/unexpected_cfgs (warn);
  no pedantic clippy, no forbid(unsafe_code). `cargo clippy -p brassclaw_host_runtime --all-targets
  -- -D warnings` green BOTH default + `--features postgres`; `cargo test --lib` → 185 passed / 0
  failed (loader has no own tests yet — those are slice 4's fixture cdylib round-trip).
- **C.3 SLICE 4 — fixture cdylib + loader round-trip unit tests (DONE + shipped `1f093161`/slice-3 then
  this slice-4 commit).** Added `#[cfg(test)] mod tests` to dynamic_tool_loader.rs. The fixture is a
  SELF-CONTAINED cdylib (std-only — no serde_json dep, so it compiles with bare `rustc --crate-type
  cdylib` and no --extern): exports `#[no_mangle] extern "C" fn brassclaw_tool_invoke` +
  `brassclaw_tool_drop_out` matching the ABI; echoes the request by embedding the raw request JSON as
  the `"request"` value of a `CdylibResponse::ok` payload via `format!` (no JSON parse needed — the
  request is already valid JSON so embedding it verbatim yields valid JSON). Allocates the response
  buffer with `std::alloc::alloc`/`dealloc` (Layout from_size_align(len,1)). `compile_fixture_cdylib`
  writes the source to a `tempfile::tempdir()`, runs `rustc --edition 2021 --crate-type cdylib -o
  <fixture_echo.{dylib|so|dll}> <src>`, returns `Option<(TempDir, PathBuf)>` — None (skip) if rustc
  unavailable or compile fails; the TempDir is held by the test so the artifact survives the dlopen.
  6 tests: `load_invoke_unload_round_trip` (THE end-to-end proof: dlopen + bind + JSON ABI invoke +
  assert echoed result + request echo + unload + is_loaded/loaded_count transitions),
  `load_replaces_existing_binding` (re-load same name → count stays 1 + invoke works),
  `unload_all_clears_every_loaded_tool` (two names same artifact → count 2 → unload_all → 0),
  `invoke_not_loaded_returns_not_loaded_error`, `unload_not_loaded_returns_not_loaded_error`,
  `load_missing_file_returns_load_error` (bogus path → Load variant + not loaded). **ALL 6 PASS** —
  the real dlopen/bind/invoke/unload mechanics are proven on this host (rustc 1.95, macOS .dylib).
  clippy --all-targets green (default); lib test count now 191 (185 prior + 6 new).
- **C.3 SLICE 5 — executioner dispatch fallthrough via a port trait (DONE + shipped `73a722ac`/slice-4
  then this slice-5 commit).** KEY FINDING: `brassclaw_engine` does NOT depend on
  `brassclaw_host_runtime` (host_runtime is a system-service crate DOWNSTREAM of the engine), so the
  orchestrator cannot hold a `DynamicToolLoader` directly — it needs a PORT TRAIT (the same
  engine↔composition boundary that produced the `RetrievalSource` mirror). New engine module
  `executor/dynamic_tool_port.rs` (+ `pub mod` + `pub use {DynamicToolPort, DynamicToolPortError}`
  from `executor/mod.rs`): `trait DynamicToolPort: Send + Sync` with `is_loaded(&self, name)->bool`
  + `invoke(&self, name, args: Value)->Result<Value, DynamicToolPortError>` (sync — the loader's
  invoke is sync; Send+Sync matches the `RetrievalSource: Send + Sync` precedent so composition can
  wrap the Send-but-not-Sync `DynamicToolLoader` in a `Mutex` for the impl, DEFERRED to C.5/C.6);
  `DynamicToolPortError` thiserror enum (NotLoaded{tool}/Invoke{tool,reason}, `#[derive(Debug, Clone,
  Error)]` — Clone is harmless + needed by the test mock's canned-result cell). Orchestrator wiring:
  new `execute_orchestrator` param `dynamic_tools: Option<&Arc<dyn DynamicToolPort>>` (mirrors
  `_retrieval_source: Option<&Arc<dyn RetrievalSource>>`); a new match arm `other if call.method_call
  =>` BEFORE the `other => NotFound` fallthrough routes unknown `host.<name>` calls to
  `dispatch_dynamic_tool` (Some(port)) or NotFound (None). Helpers `dispatch_dynamic_tool` (is_loaded
  → NotFound; else build JSON args, invoke, `Return(json_to_monty)` on Ok / `Error(MontyException::
  RuntimeError)` on Err) + `dynamic_call_args_to_json` (positional args[1..] keyed `__arg{i}` + kwargs
  under their string keys → JSON object = `CdylibRequest.args`). ExecutionLoop threading via the
  BUILDER pattern (low-impact — no `new`/caller changes): new field `dynamic_tools: Option<Arc<dyn
  crate::executor::DynamicToolPort>>` + `with_dynamic_tools(port)` builder + `self.dynamic_tools.
  as_ref()` passed at the `execute_orchestrator` call site. The two existing `ExecutionLoop::new`
  callers (scripting.rs child_loop, runtime/manager.rs exec_loop) do NOT call the builder → field stays
  None → the fallthrough is DORMANT until C.5/C.6 wires a real loader-backed impl. 4 mock-port unit
  tests (`dynamic_call_args_to_json_builds_kwargs_object`, `dispatch_dynamic_tool_loaded_returns_json_
  as_monty` + asserts forwarded args payload, `dispatch_dynamic_tool_not_loaded_returns_not_found`,
  `dispatch_dynamic_tool_invoke_error_returns_exception`) — ALL PASS; 545 prior lib tests filtered out.
  `cargo clippy -p brassclaw_engine --all-targets -- -D warnings` green BOTH default +
  `--features skills-db` (the change is feature-agnostic — no cfg gates). **C.3 COMPLETE.** Next: C.4
  (mode-driven security + WebUI panel).

- **C.4 slice 1 — V068 migration + `brassclaw_turns::run_profile::security` types + `LoopSecurityPort`
  (DONE).** Forks LOCKED all A (F1=A six layers individually toggleable; F2=A new tenant-scoped
  `reborn_security_settings` table; F3=A mode auto-detected per-turn from `host.resolve_intent` +
  per-layer Auto/ForceOn/ForceOff overrides; F4=A data+UI+port ONLY — enforcement deferred to C.6 the
  driver). Durability steer: build nothing C.7 deletes (C.7 = engine Model-A retirement only —
  `execute_orchestrator`/`ExecutionLoop`/`ThreadManager`/`brassclaw_engine::runtime`+`default.py`; none
  of which C.4 touches). Driver = C.6; C.7 = retirement only. **No DB-less mode** — Postgres always used;
  DROP the V034 `'__system__'` seed-row pattern (a missing tenant row →
  `SecurityModeConfig::default()` all-Auto; WebUI PUT upserts on first save). Slice 1 artifacts: (a)
  `crates/brassclaw_pg/migrations/V068__reborn_security_settings.sql` — `reborn_security_settings`
  table, `tenant_id TEXT NOT NULL` + UNIQUE(tenant_id) (operator-level, no user_id), 6 override TEXT cols
  `policy/leases/gate/event_emission/sensitive_tool_scoping/namespace_filtering_override` each
  `NOT NULL DEFAULT 'auto' CHECK IN ('auto','on','off')`, created_at/updated_at + `set_updated_at()`
  trigger, NO seed row; (b) `crates/brassclaw_turns/src/run_profile/security.rs` — `SecurityMode{Matching,
  NonMatching}` + `SecurityLayer{Policy,Leases,Gate,EventEmission,SensitiveToolScoping,NamespaceFiltering}`
  (+ `ALL_SECURITY_LAYERS` const) + `SecurityLayerOverride{Auto,ForceOn,ForceOff}` (serde rename to
  `auto`/`on`/`off` + `as_str`/`FromStr`/`Display` for DB TEXT) + `ResolvedSecurityLayers` (6 bools +
  `is_active(layer)`) + `SecurityModeConfig` (6 override fields + `default()`=all-Auto + `override_for` +
  `resolve(layer,mode)` + `resolve_all(mode)`) + `SecurityConfigError{Load,Deserialize}` (manual
  Display/Error — turns-crate convention, no thiserror in-module) + `#[async_trait] SecurityConfigSource::
  load_config`; auto-default table: Matching→policy/leases/gate/sensitive/namespace=false,
  event_emission=true; Non-Matching→all six=true; ForceOn→true / ForceOff→false win regardless of mode;
  (c) `LoopSecurityPort: Send + Sync` + `NoSecurityConfig` default in `host.rs` mirroring
  `LoopRetrievalPort`/`NoRetrieval` (sync accessor `security_config_source()->Option<&dyn
  SecurityConfigSource>`); (d) `mod security;` + `pub use security::{...}` + host `pub use` additions
  (`LoopSecurityPort`, `NoSecurityConfig`) in `mod.rs`. 9 unit tests PASS (default all-Auto; Matching
  defaults; Non-Matching defaults; ForceOn/ForceOff override; override str round-trip; config serde
  round-trip; is_active accessor; 6-entry const). `cargo clippy -p brassclaw_turns --all-targets -- -D
  warnings` green (single config — turns has NO skills-db feature). `cargo check -p brassclaw_reborn` clean
  (purely additive — agent_loop/host_runtime/loop_support all check). Two clippy fixes: struct-literal
  `..Default::default()` instead of `let mut cfg = ...; cfg.x = ...` (`field_reassign_with_default`).
  Next: C.4 slice 2 (`PgSecuritySettingsStore` + `impl SecurityConfigSource` in composition).

- **C.4 slice 2 — `PgSecuritySettingsStore` + `impl SecurityConfigSource` in composition (DONE).**
  Precedent: `pg_monty_vm_settings.rs` + `pg_user_preference_store.rs` — both use
  `#[cfg(feature="postgres")] mod inner { ... }` + `#[cfg(feature="postgres")] pub(crate) use inner::...;`,
  `pool.get().await` (deadpool), `client.query_opt(sql, &[&params])` / `client.execute(...)`,
  `tracing::debug!` (never `info!`/`warn!`), local thiserror or direct trait-error mapping. New file
  `crates/brassclaw_reborn_composition/src/pg_security_settings_store.rs`: `PgSecuritySettingsStore { pool:
  Arc<PgPool>, tenant_id: String }` — tenant captured at construction because `SecurityConfigSource::
  load_config(&self)` takes NO tenant arg (the C.6 driver constructs one per-turn-tenant; the WebUI route
  constructs one per authenticated operator session). `load() -> Result<SecurityModeConfig,
  SecurityConfigError>`: SELECT 6 override cols WHERE tenant_id=$1; `None` → `SecurityModeConfig::default()`
  (all-Auto, no DB-less seed); `Some(r)` → `SecurityLayerOverride::from_str(r.get::<_,&str>(i))` per col
  (`FromStr::Err = SecurityConfigError`, so `?` propagates directly — no `map_err`). `save(&cfg)`:
  INSERT…ON CONFLICT ON CONSTRAINT `reborn_security_settings_tenant_unique` DO UPDATE SET all 6 + updated_at
  = now(), then re-`load()` (returns DB-coerced row). `#[async_trait] impl SecurityConfigSource` forwards
  `load_config` → `self.load()`. Errors: pool/pg → `SecurityConfigError::Load(e.to_string())`; bad override
  text → `SecurityConfigError::Deserialize` (via `from_str`). Registered `pub(crate) mod
  pg_security_settings_store;` in `lib.rs` (no mod-level cfg gate — mirrors `pg_monty_vm_settings`; the
  file's inner `#[cfg(feature="postgres")]` makes the module empty when postgres off). `#[allow(dead_code)]`
  on struct + impl + `#[allow(unused_imports)]` on the re-export — no caller yet (slice 3 WebUI route is the
  first caller; C.6 the driver) — to be removed when wired. Clippy
  `-p brassclaw_reborn_composition --all-targets -- -D warnings` green BOTH default + `--features skills-db`
  (postgres is a default feature so both configs compile the new module). No DB unit test (DB-backed —
  consistent with the precedent stores which have no tests; the resolver logic is fully covered by slice-1
  turns tests). Disk 89%/22-21Gi throughout — no clean needed. Next: C.4 slice 3 (WebUI backend route
  GET/PUT `/security-settings` — constructs the store per session, calls `load`/`save`, removes the
  `#[allow(dead_code)]`/`#[allow(unused_imports)]`).

- **C.4 slice 3 — WebUI backend route GET/PUT `/api/settings/security` (DONE).** 3-crate slice, the
  first caller of `PgSecuritySettingsStore`. Architecture: composition's `webui.rs` only *wires* stores
  (constructs `Pg*Store`, wraps `Arc<dyn Trait>`, calls `api.with_*_store(...)`); the route handler + store
  trait + service methods live in `brassclaw_product_workflow` + `brassclaw_webui_v2`. Key difference from
  monty-vm: the security store is **tenant-scoped (no user_id/project_id)** — the trait's `get`/`upsert`
  take only `&self` (tenant captured at construction); service methods take `caller` for auth-gating only.
  Edits: (1) `brassclaw_product_workflow/src/settings.rs` — `SecuritySettingsError{Unavailable,Invalid,
  Internal}` (thiserror) + `#[async_trait] SecuritySettingsStore` (`get`/`upsert` returning fully-qualified
  `brassclaw_turns::run_profile::SecurityModeConfig`); re-exported via `lib.rs`; `RebornServicesApi` 501
  stubs + real impls in `reborn_services.rs` + `security_settings` field + `new()` + builder +
  `map_security_error` (Invalid→400, Unavailable→503, Internal→500). (2) `brassclaw_webui_v2` —
  `get/put_settings_security` handlers + consts + descriptor fns (GET=read_policy, PUT=mutation_policy
  body_limit_kib(4)) + list registration + `.route(...)` mount. (3) `brassclaw_reborn_composition/src/
  webui.rs` — wires `PgSecuritySettingsStore::new(Arc::clone(pool), runtime.webui_tenant_id())` via
  `.with_security_settings_store(...)` under `#[cfg(feature="postgres")]`; `pg_security_settings_store.rs`
  gains `#[async_trait] impl SecuritySettingsStore` (`get`→`load`, `upsert`→`save`) +
  `map_security_settings_error` (`Load`→`Internal`, `Deserialize`→`Invalid`) and the `#[allow(dead_code)]`/
  `#[allow(unused_imports)]` are removed (store now has callers). **Import fix:** `SecurityModeConfig` is
  turns-native; `brassclaw_webui_v2` only has `brassclaw_turns` as a **dev-dependency** (line 41, under
  `[dev-dependencies]`), so `use brassclaw_turns::run_profile::SecurityModeConfig;` in the lib `handlers.rs`
  failed with E0433. Resolution matching the `pub use brassclaw_llm::ProviderRole;` precedent: re-export
  `pub use brassclaw_turns::run_profile::SecurityModeConfig;` in `brassclaw_product_workflow/src/lib.rs`,
  import it from `brassclaw_product_workflow::{...}` in the handler (same type the `RebornServicesApi`
  methods return — types unify). Also added `WEBUI_V2_PATTERN_SETTINGS_SECURITY,` to the `router.rs`
  descriptor import block (was missing → E0425). Clippy green: `brassclaw_product_workflow` +
  `brassclaw_webui_v2` (single config each — neither has a `skills-db` feature) +
  `brassclaw_reborn_composition` (default + `--features skills-db`). No DB unit test (DB-backed — CRUD
  exercised at the integration tier, consistent with monty-vm/user-preference precedent). Disk
  90%/20Gi — at the line, no clean. Next: C.4 slice 4 (WebUI SPA security panel).

- **C.4 slice 4 — WebUI SPA security panel (DONE; C.4 COMPLETE).** SPA is vanilla JS
  (ES modules + `html` tagged template + React hooks), not a bundler build — files served
  straight from `brassclaw_webui_v2_static/static/` (build.rs globs recursively + `include_bytes!`s
  every file; no JS syntax validation at build time). Precedent: `monty-vm-tab.js` (`Card` +
  `Button` + `useT`, load-on-mount, save-puts-whole-config, skeleton/error/saved-ok). New
  `components/security-tab.js` — `SecurityTab` renders the 6 layers as three-state `Auto`/`On`/`Off`
  segmented toggles (`OVERRIDE_VALUES = ["auto","on","off"]`, active = primary Button, others =
  secondary), each row = label + desc + toggle, plus Save + Reset-all-to-Auto. `LAYERS` array maps
  the 6 `*_override` field keys → i18n label/desc keys. Wire type is the BARE `SecurityModeConfig`
  (handler returns `Json<SecurityModeConfig>`, no `.settings` wrapper) so `fetchSecuritySettings()`
  → config directly, `updateSecuritySettings(config)` PUTs + returns it. `settings-api.js` adds the
  2 fns (`/api/settings/security` GET/PUT). `settings-schema.js` registers `{ id: "security",
  labelKey: "settings.security", icon: "shield" }`. `settings-page.js` imports `SecurityTab`
  (alphabetical: after ScaffoldTab, before SkillsTab) + `security: html\`<${SecurityTab}
  searchQuery=${searchQuery} />\`` in tabContent. i18n: added `settings.security` + `security.*`
  block (title/intro/6 label+desc pairs/auto/on/off/resetAll/saved/failedLoad) to `en.js` ONLY —
  matches the en-only convention (`montyVm.*` is en-only; verified `montyVm.status` appears in no
  other locale). `translate()` fallback `packs[lang]?.[key] || packs["en"]?.[key] || key` covers the
  other 10 locales (ar/de/es/fr/hi/ja/ko/pt-BR/uk/zh-CN) → they show English for the new tab until
  translated. `cargo check -p brassclaw_webui_v2_static` clean; generated `assets_generated.rs`
  contains `security-tab.js` (build.rs reglobbed). **C.4 COMPLETE** — all 4 slices shipped (V068 +
  turns types + port; PgSecuritySettingsStore; backend route; SPA panel). Mode-gated wrapper
  enforcement + bind-time namespace filtering deferred to C.6 (the driver, first consumer via
  `LoopSecurityPort`). Next: C.5 (basic-mode orchestrator script).

- **C.5 grounding + 3 locked forks (SUPERSEDED by the Phase HI redirect below).**
  C.5 = the built-in Phase-1 basic-mode orchestrator harness (receive input →
  `host.resolve_intent` → dispatch; match → `host.compose_orchestrator` + run
  the assembled recipe program; no-match → prompt-assembly recipe +
  `host.kohai_complete`; answer → `host.post_reply` → `host-save-history` →
  kohai/sempai). Forks LOCKED: **Fork1=A** (compose_orchestrator returns ONE
  assembled self-contained Python program string; the script runs it; Tier 0/1
  logic lives inside the assembled program), **Fork2=B** (restructure
  `default.py` — SUPERSEDED, see below), **Fork3=A** (script exposes a per-turn
  entry fn `handle_turn(user_input)`; the C.6 cross-turn persistent VM session
  calls it each turn).
- **New orchestrator, NOT restructure `default.py` (user correction).** Mindmap
  line ~321 records D-C2 as a pending fork; line ~256 records the lock as
  "restructure `default.py`" — but that contradicts C.7 ("delete `default.py`
  — sole caller of the retired meta-primitives"). Resolution locked: a **NEW**
  built-in basic-mode orchestrator script `crates/brassclaw_engine/orchestrator/
  basic_mode.py` + a new `BASIC_MODE_ORCHESTRATOR` const (`include_str!`); the
  old `default.py`/`DEFAULT_ORCHESTRATOR` stay untouched → C.7 deletes them.
  Fix mindmap D-C2 + the C subplan accordingly (pending).
- **Monty exec DISCOVERY — material mechanism blocker, resolved.** Monty
  0.0.16 (git checkout `/Users/ollama/.cargo/git/checkouts/monty-…142807b/`) has
  **NO `exec`/`eval`/`compile` builtin** (zero matches). Fork1=A said "the
  script execs the assembled program" — but Python `exec` isn't in Monty.
  Resolution (user): the basic Monty calls `host.compose_orchestrator` → gets
  the assembled self-contained Python (skills + prompt variables like a path
  baked in by the composer) → **Monty runs that code string itself** via a host
  callable **`host.run_program`**; the composer does NOT run it (Monty needs the
  skill info + variables); the driver is NOT in the middle. Feasible —
  precedent: the retired `__execute_code_step__` + `execute_code`
  (scripting.rs:519) both create a `MontyRun` from a code string + drive it.
- **Skills reframe (user).** Skills are **instructions Monty uses to write code
  for itself + run it** (not static code baked into a program). The composer
  **gathers** materials (skill instructions + PythonCode pieces + prompt
  variables); **Monty writes/assembles the python + runs it** via
  `host.run_program`.
- **MAJOR REDIRECT — Phase HI "Common Component Syntax + Composition System"
  (user steer, 2026-09-03; the new primary work, prerequisite for C.5).** Step B
  delivered the dual-nature syntax for `Recipe` (class 21) ONLY. Phase HI extends
  it to **ALL** component classes + builds the **composition-system** (read a
  component's machine form → split rust/orchestrator → compose the rust side →
  emit exact reproducible per-step python) + **thorough docs** (items a–i /
  f1–f8). `host.compose_orchestrator` can only emit exact python once every
  class shares one unambiguous machine-readable syntax + the composition rules,
  so **Phase HI is a prerequisite for C.5/C.6** — C.5 implementation is deferred
  until Phase HI lands. Component-class landscape grounded from
  `doc_type_to_class_code` (retrieval_source.rs:1449) + `db_tool_source.rs`:
  Tool=0, Skill=3, Spec=12, ToolSkill=13, Plan=14, Summary=15, Lesson=18,
  Issue=19, Note=20, Recipe=21, PythonCode=22, ExtensionCatalogue=23 (extra
  codes from `intent_system::class_label` audited in HI.1). Nested subplan:
  `./docs/agents-v3/subplan_problem_phaseHI_common_component_syntax_of_saved_plan_to_v3.md`
  (HI.0 design → HI.1 audit → HI.2–HI.9 per-class → HI.7 composition-system →
  HI.10 docs; 5 open forks F-HI-1…F-HI-5). Pre-existing Zenflow step
  `d61dca66-…` ("Phase HI - Syntax Invention", sort_order 30, Pending) is the
  tracker — original Step-B scope DONE + superseded by this expanded scope.
  Parent-plan reference inserted into `saved_plan_to_v3.md` between Step B and
  Step C.5. **Sequence: resolve forks → HI.0 spec → HI.1 audit → HI.2–HI.9
  per-class → HI.7 composition-system → HI.10 docs → resume C.5/C.6/C.7 → A.**
- **Phase HI forks LOCKED (user, 2026-09-03) + F-HI-4 refinement + C.4.5
  consolidation.** Forks: **F-HI-1=A** (IBS `BuildInstruction` `rust_steps`+
  `orchestrator_steps` + per-class `step_link` = the universal machine-readable
  form for ALL classes, extended from Recipe); **F-HI-2=A** (`{{vars.slotN}}`/
  `{{component_name}}` template syntax the composer bakes in — `{{component_name}}`
  IS the include mechanism: the composer inlines the referenced mini-PythonCode
  component's body at that slot; `{{vars.slotN}}`/`{{user_input}}` = variable
  data substitution); **F-HI-3=B** (composer returns a **structured step list**,
  NOT a single baked program string); **F-HI-4 = "the composition system IS the
  IBS"** + refinement (below); **F-HI-5=C** (`recipe`(21) upgraded first — the
  Step B dual-nature reference — then the other classes). **F-HI-4 refinement
  (user):** the **IBS** (`instruction_builder.rs`, Phase A `build_instruction`→
  `BuildInstruction`) **IS the composition system**; `host.compose_orchestrator`
  is **reclassified** from C.2's "net-new host.* Tool" seed into a **ToolSkill/
  Skill component that thin-calls the IBS** — NOT bespoke Rust. The IBS, when
  driven, **creates the rust dynamic plugin** (cdylib load directives via C.3
  `DynamicToolLoader`) **+ the Monty stuff**, and hands Monty a **predefined
  structured output** `{ skills, steplist[{step_id, instructions,
  executable_code, tool_bindings}], rust_directives, variables }` so Monty can
  reliably handle it (iterate steplist, use skills, run each step's
  `executable_code` via `host.run_program`, load rust plugin per
  `rust_directives`). **Less new Rust** — the IBS core already exists (Phase A);
  C.4.5.17 extends it + mints the compose_orchestrator Skill. **Consolidation
  (user):** the two drafts merged — canonical subplan =
  `subplan_problem_stepC4_5_common_component_syntax_of_saved_plan_to_v3.md`
  (Phase HI folded into Step C as **C.4.5**, F5=B; slices C.4.5.0–C.4.5.19,
  recipe-first per F2=C); `subplan_problem_phaseHI_…md` is now a redirect stub.
  **Grounded 2026-09-03: NONE of C.4.5.1–C.4.5.19 implemented yet** — IBS core
  exists (Phase A, Recipe-only `step_link`→`BuildInstruction`); compose_orchestrator
  is a C.2 seed placeholder (no handler in orchestrator.rs); host.run_program
  net-new; per-class syntax upgrades + predefined structure + rust-plugin
  directives all pending. Next: C.4.5.1 (recipe alignment, F2=C recipe-first).
- **C.4.5.1 — Recipe (class 21) alignment DONE (2026-09-03).** Recipe is the
  reference class (F2=C) + already carried the Step B dual-nature machine form
  (RecipeVariant.step_link → IBS build_instruction → BuildInstruction; UUID
  StepEntry.include = component-include; RecipeVariant.variable_patterns =
  variable spec; check_variant_descriptions Q1 gate). User chose fork option C
  (B + explicit gate). Deliverable: (1) formalised the `{{...}}` placeholder
  grammar in the stepC4_5 contract (items c/h) — `{{vars.NAME}}`/`{{vars.slotN}}`
  slot-var substitution, `{{user_input}}` raw input, `{{component_name}}`
  structural include (composer inlines mini-PythonCode body; machine form =
  UUID include); composer (C.4.5.17) is the sole baker, Q1 validates structure
  only, baked values are JSON-string-literal-escaped; (2) added explicit Q1 gate
  `check_variant_machine_form` in recipe_validator.rs — validates
  variable_patterns (name non-empty + pattern regex compiles under
  RECIPE_REGEX_SIZE_LIMIT) for v3 variants + parses step_descriptions when
  authored + rejects nil include UUIDs / malformed JSONB (legacy Null/empty
  exempt); wired into validate_recipe; (3) 5 gate tests + 1 IBS round-trip test
  (`recipe_machine_form_round_trips_through_ibs`). No schema change. Both
  configs clippy-clean (default + --features skills-db); 47 recipe tests green.
- **C.4.5.2 — PythonCode (class 22) + placeholder/include mechanism DONE
  (2026-09-03).** F3=A structural includes + Fork 2-A=A (new JSONB `includes`
  column `Vec<Uuid>` via V069) + Fork 2-B=B (Q1=placeholder well-formedness +
  non-nil UUIDs; referential deferred to Phase I/N). Deliverable: (1) migration
  V069 `ALTER TABLE reborn_python_code ADD COLUMN includes JSONB NOT NULL
  DEFAULT '[]'` — machine form of `{{component_name}}` structural includes,
  mirrors recipe `StepEntry.include`, default '[]' keeps pre-existing rows
  valid; (2) `PgPythonCode`/`NewPgPythonCode` get `includes: Vec<Uuid>`;
  `PYTHON_CODE_SELECT` appends `includes` at index 25; `decode_python_code_row`
  decodes JSONB→Vec<Uuid> (map_err→Db); INSERT adds `$14` (encode Vec→Value);
  12 seed `NewPgPythonCode` sites in seed_builtin_host.rs updated via a single
  `replace_all` on the PythonCode-unique `01:monty` consumer_tags line
  (`includes: vec![]`); test helper `new_row` + column-count pin (26) updated;
  round-trip test asserts non-empty includes (docker-gated); (3) explicit Q1
  gate `validate_python_code_placeholders` in component_validator class-22 arm —
  scans body for `{{ ... }}`, enforces balanced braces + recognised kinds
  (`vars.NAME`/`vars.slotN`/`user_input`/`component_name` via
  `is_recognised_python_placeholder`) + non-nil include UUIDs read from
  `GenericComponent::extra = {"includes":[...]}` (absent extra/includes =
  leaf, allowed); 6 engine gate tests (valid 4-kind passes; unbalanced /
  unrecognised / nil-include / bad-include-uuid fail; component-placeholder-
  without-includes passes = deferred-referential boundary). PythonCode carries
  NO `variable_patterns` field (vars flow from recipe/caller). Both configs
  clippy-clean (engine + composition, default + --features skills-db); 9 class22
  + 47 recipe + 6 composition tests green. Next: C.4.5.3 `tool_skill`(13).

- **C.4.5.3 — `tool_skill`(13) COMPLETE + shipped `83e7919c` (2026-09-03).**
  Forks LOCKED via ask_user: **3-A=A** (dedicated `13 =>` arm calling the
  canonical `validate_tool_skill` — full agentskills.io validation: name format,
  desc actionable, token budget, tool_name non-empty+in `available_tools`,
  param_template object, param_schema entries, tool-name-count warning; closes
  the prior `12..=14` catch-all gap that ran soft-budget only — Generic/Recipe
  payloads → error, mirrors class 0); **3-B=A** (after the dead-column
  investigation: V051 lines 8-9 explicitly document `queue_code`/
  `validation_errors` as pre-centralization remnants slated for V059/Phase N
  drop — the central `reborn_validation_queue` tracks lifecycle via `state`
  (1-4) + its OWN `validation_errors` (V051:72), NOT via the component-table
  `queue_code`; no Rust reader touches `reborn_tool_skills.{queue_code,
  validation_errors}` — retrieval_source selects neither, pg_tool_skill_store
  has no decode SELECT, only DDL defaults ever populated them; recipes/skills/
  extensions keep theirs (still live in their stores) → out of scope; the
  workspace-wide legacy drop is V059/Phase N; V059 does NOT exist yet so the
  future V059 uses `DROP COLUMN IF EXISTS` and no-ops on this table → V070 drops
  the 2 legacy cols from `reborn_tool_skills` ONLY now); **3-C=A + full includes
  functionality** (validate `{{...}}` grammar on Q1 across all ToolSkill text
  fields + serialized `param_template` + `param_schema[].description`; AND
  ToolSkill gets the FULL includes mechanism — `{{component_name}}` structural-
  include recognition + `includes` column, mirroring PythonCode C.4.5.2).
  Deliverable: (1) migration **V070** `reborn_tool_skills_syntax` — `DROP COLUMN
  IF EXISTS queue_code`, `DROP COLUMN IF EXISTS validation_errors`, `ADD COLUMN
  IF NOT EXISTS includes JSONB NOT NULL DEFAULT '[]'`; (2) `ToolSkill` struct
  (`recipe.rs:295`) gains `#[serde(default)] pub includes: Vec<uuid::Uuid>`
  (backward-compatible — old JSON without includes → `vec![]`); **5 ToolSkill
  test constructions** updated (`includes: vec![]` after `category:` — one
  literal each in recipe.rs, recipe_matcher.rs, recipe_validator.rs,
  component_validator.rs `base_skill`, recipe_store.rs `sample_skill`); (3) store
  extend — `NewPgToolSkill` gains `includes: Vec<Uuid>`; `insert()` encodes
  `serde_json::to_value(&row.includes)` + binds `$17`; INSERT column list +
  VALUES → 17 params; **8 seed `NewPgToolSkill` sites** in seed_builtin_host.rs
  updated (`includes: vec![]`, each anchored on its unique `ts-host-*` name); no
  decode SELECT exists (store only INSERTs + name→id lookup) so the read path
  (retrieval_source UNION) is untouched — the composer (C.4.5.17) fetches
  includes separately; (4) Q1 gate — `component_validator.rs` catch-all
  `12..=14 | 17..=20` → `12 | 14 | 17..=20`; new dedicated `13 =>` arm =
  `RecipeValidator::validate_tool_skill(skill, available_tools)` +
  `validate_tool_skill_placeholders(skill, &mut result)`; Generic/Recipe →
  "ToolSkill class requires a ToolSkill payload"; extracted shared
  **`validate_placeholder_grammar(content, label, result)`** (the balanced-`{{}}`
  + recognised-kind scan loop); refactored `validate_python_code_placeholders` to
  call it (behavior-preserving — label="PythonCode body" keeps the exact
  "unbalanced"/"not a recognised kind"/"`{{`" substrings the 6 shipped class22
  tests assert; unbalanced early-return is now per-field but the class22
  unbalanced test uses `extra:None` so the includes check returns immediately);
  added **`validate_includes_non_nil_uuids(&[Uuid], label, result)`** (parsed
  form; PythonCode keeps its own JSON-string-parse loop); added
  `validate_tool_skill_placeholders` scanning `description`, `preconditions`,
  `error_handling`, `code_snippet` (if Some), serialized `param_template`, each
  `param_schema[].description` + `skill.includes`; (5) **6 engine gate tests**
  (valid 4-kind across fields + non-nil include passes; unbalanced / unrecognised
  `{{bogus}}` / nil-include / Generic-payload-errors / empty-tool_name-fails —
  the last proves `validate_tool_skill` IS called, since the prior catch-all
  only did soft-budget and would NOT error on empty tool_name). ToolSkill has NO
  `variable_patterns` field (vars flow from recipe/caller + `{{vars.name}}`
  lives in `param_template`). Both configs clippy-clean (engine + composition,
  default + `--features skills-db`, `-D warnings` after `--`); disk 93%/15Gi →
  `cargo clean -p brassclaw_engine` before compile (freed 2.1GiB); engine 567 +
  composition 682/689 lib tests green. **Zenflow step `bc3f81d4` (HI.3, sort 34)
  marked Completed.** Next: C.4.5.4 `tool`(0).

- **C.4.5.4 — `tool`(0) COMPLETE + shipped `06718944` (2026-09-03).** Forks
  LOCKED via ask_user (2 rounds): **4-A=A** (drop all 5 dead legacy cols from
  `reborn_tools`) + check `builtin_stuff_v3.md`; **4-B-followup=A** (reverse
  V067: drop `cdylib_artifact_path` from `reborn_tools` — dead, misplaced; the
  cdylib load directive is a composition concern that moves to recipe-step/
  toolskill in C.4.5.17 — AND add `capability_id TEXT NOT NULL DEFAULT ''`, the
  rust-side common form of a Tool = the Executioner's dispatch id); **4-C=A**
  (add `validate_tool_skill_placeholders` to the class-0 ToolSkill-payload arm,
  mirroring class 13). Grounding: `reborn_tools` (V030) had the FULL 5-col
  legacy set (queue_code, validation_errors, review_feedback, review_attempts,
  rejected_at) — all DDL-default-only; the central `reborn_validation_queue`
  tracks lifecycle via `state`+its own `validation_errors`/`review_feedback`;
  the Q2 graduation `approve()` UPDATE (validation_queue.rs:466) only sets
  `validation_status='validated'`, never touches the legacy cols; no Rust
  reader/writer (`pg_tool_store` INSERT omits them; `db_tool_source` SELECTs
  only `name`; `06-tools-system.md:144` confirms "Phase N centralises them");
  `parent_mission_id` already dropped by V064. `cdylib_artifact_path` (V067) had
  ZERO Rust readers/writers (V067 only created the column + a partial index;
  `NewPgTool` never set it; `db_tool_source` doesn't read it) — dead.
  `builtin_stuff_v3.md` Step 1.1 plans Tool rows with `capability_id` (e.g.
  "builtin.shell") + NO cdylib_artifact_path: Tools are ready-to-run Executioner
  units (built-in = static dispatch; dynamic = a cdylib that just needs loading)
  and do NOT pass IBS to be rebuilt. The class-0 Q1 arm reuses
  `ComponentPayload::ToolSkill` whose `tool_name` field CARRIES the capability_id
  (test fixture line 798 `tool_name: "builtin.shell"`), so `validate_tool_skill`'s
  tool_name-non-empty check IS the capability_id-non-empty gate. Deliverable:
  (1) migration **V071** `reborn_tools_syntax` — `DROP INDEX IF EXISTS
  reborn_tools_cdylib_path_idx`; `DROP COLUMN IF EXISTS cdylib_artifact_path`
  (reverses V067); `DROP COLUMN IF EXISTS` queue_code/validation_errors/
  review_feedback/review_attempts/rejected_at (the 5 legacy); `ADD COLUMN IF NOT
  EXISTS capability_id TEXT NOT NULL DEFAULT ''`; backfill `UPDATE reborn_tools
  SET capability_id = name WHERE capability_id = ''` (idempotent; for the seeded
  host.* tools capability_id == name); (2) `NewPgTool` (pg_tool_store.rs) gains
  `capability_id: String`; INSERT column list + VALUES → 15 params ($15
  capability_id); **all 8 host.* seed Tool rows** in seed_builtin_host.rs
  updated (`capability_id: "host.X".into()` == name for host.* bridge tools:
  resolve_intent, compose_orchestrator, post_reply, fetch_component,
  kohai_complete, check_signals, validate_component, resolve_component_by_name);
  (3) Q1 gate — class-0 arm now `let mut result = validate_tool_skill(...);
  validate_tool_skill_placeholders(skill, &mut result); result` (placeholder
  grammar on description/preconditions/error_handling/code_snippet/
  param_template/param_schema + non-nil includes; for class 0 these are concrete
  → no-op for valid tools); (4) **3 engine gate tests** (valid capability_id
  passes; unbalanced `{{` in preconditions fails; empty tool_name=capability_id
  fails — proves the capability_id-non-empty gate runs). Both configs clippy-
  clean (engine + composition, default + `--features skills-db`, `-D warnings`
  after `--`); disk 95%/11Gi → `cargo clean -p brassclaw_engine -p
  brassclaw_reborn_composition` before compile (freed 10.1GiB → 20Gi Avail);
  engine 570 (567+3 new) + composition 689 lib tests green. **Zenflow step
  `33268a15` (HI.4, sort 35) marked Completed.** Next: C.4.5.5 `skill`(1/2/3/10)
  + command syntax (item e).

- **C.4.5.5 — `skill`(1/2/3/10) + command syntax (item e) COMPLETE + shipped
  `9a1ccbd5` (2026-09-03).** Forks LOCKED via ask_user (1 round, 4 questions):
  **5-A=A** (drop all 5 legacy cols via V072 AND refactor `DbSkillStore` to
  stop referencing them — rely on `validation_status` + central
  `reborn_validation_queue` for lifecycle, mirroring the reborn_tools V071 path);
  **5-B=A** (V072 drops the old class_code CHECK + adds `CHECK (class_code IN
  (1,2,3,10,50))` so the table actually holds 10/50 as the code assumes — enables
  C.5/C.6 to save the orchestrator script as a class-10 row); **5-C=A**
  (placeholder-grammar gate on class 10/50 content only; skills 1-3 are pure
  narrative → no gate); **5-D=A** (command-syntax item e is docs-only — C.4.5.18
  documents the `ts-`/`skill-`/`pc-`/`shell-` backtick-name convention; Q1 does NOT
  enforce narrative references). Grounding: read `builtin_stuff_v3.md` skill
  sections — **Class 1** = leaf skill (`skill-shell-run`/`skill-shell-safe-check`):
  one tool one concern, `body` is orchestrator narrative referencing a ToolSkill by
  name, NO `tool_name`/`param_schema`; **Class 2** = domain skill (`skill-shell`)
  references leaf skills, two-tier (Tier-0 fixed-literal pre-validated / Tier-1
  custom/user-composed); **Class 3** = higher-level LLM-tier. `intent_examples`
  carries an intent-system `class` (1/2/3/4 classifier) SEPARATE from the skill's
  `class_code`. Stale-plan note: PythonCode Tier-0 bodies in builtin_stuff_v3.md
  still use the retired `__execute_action__("shell", {...})` meta-primitive — that
  is a PythonCode concern (C.4.5.2-era), not a skill concern. The latent
  contradiction: `retrieval_source.rs:1052` maps `10 | 50` → `reborn_skills` +
  V061 trigger comment claims `reborn_skills (classes 1-3, 10, 50)` BUT V027's
  `CHECK (class_code IN (1,2,3))` EXCLUDES 10/50 and no migration ever widened it
  (V064 only dropped parent_mission_id; V066 only touched the source check) → class
  10/50 rows could never be INSERTed. Decisive finding: the 5 legacy cols on
  `reborn_skills` were ACTIVELY read/written by `DbSkillStore` (compiled under the
  `db-store` feature, which composition's `skills-db` feature enables via
  `brassclaw_skills/db-store`), UNLIKE `reborn_tools` (V071, dead) — so dropping
  them requires refactoring `DbSkillStore`. `DbSkillRow` consumed by
  `db_skill_loader.rs` (`row_to_json` does NOT serialize the 5; `sample_row()`
  constructs them). The 3 lifecycle methods (`mark_validated`/`mark_auto_passed`/
  `mark_auto_failed`) have ZERO callers. Deliverable: (1) migration **V072**
  `reborn_skills_syntax` — `DROP COLUMN IF EXISTS`
  validation_errors/review_feedback/review_attempts/rejected_at/queue_code (the 5
  legacy) + `DROP CONSTRAINT IF EXISTS reborn_skills_class_code_check` + `ADD
  CONSTRAINT reborn_skills_class_code_check CHECK (class_code IN (1,2,3,10,50))`
  (constraint name follows the `<table>_<column>_check` pattern V066 relied on for
  `reborn_skills_source_check`; `IF EXISTS` guards against a rename); (2)
  `DbSkillStore` refactor (`db_store.rs`) — removed all 24 legacy-col references:
  `DbSkillRow` struct fields; INSERT `queue_code` col + `'q1_auto'` literal; 3
  identical SELECT column lists (via `replace_all`); `row_from_pg` decoder; 4
  UPDATE sets (`update_content`, `mark_validated`, `mark_auto_passed`,
  `mark_auto_failed`); `mark_auto_failed` signature dropped `errors: &[String]`
  arg + `err_arr` construction (zero callers → safe); (3) `db_skill_loader.rs`
  `sample_row()` dropped the 5 field initializers; `row_to_json` needed NO change;
  (4) Q1 gate — class `10 | 50` arm now `validate_soft_budget_named`
  (BUDGET_ORCHESTRATOR=50,000) + `validate_placeholder_grammar`; skills 1-3 NOT
  gated (pure narrative); structural-only — the composer is the sole baker; (5)
  **3 engine gate tests** (class10 valid `{{user_input}}`+`{{vars.workspace}}`
  passes; unbalanced `{{vars.slot0` fails; unrecognised `{{bogus}}` fails). Both
  configs clippy-clean (engine + skills + composition, default + `--features
  brassclaw_reborn_composition/skills-db`, `-D warnings` after `--`); disk
  92%/17Gi (>90% line) → `cargo clean -p brassclaw_engine -p brassclaw_skills`
  before compile (freed 1.8GiB); tests green (engine 573 default / 584 skills-db;
  brassclaw_skills db-store 231; composition skills-db 689). **Zenflow step
  `1a94cb6c` (HI.5, sort 36) marked Completed.** Next: C.4.5.6 `action`(16).

- **C.4.5.6 — `action`(16) DB-cleanup ONLY COMPLETE + shipped `ca276c16`
  (2026-09-03).** Fork LOCKED via ask_user (1 question): **F6=A** (DB-cleanup
  only now; DEFER the step-machine/Q1-gate/syntax to C.4.5.17+C.5/C.6/C.7 — only
  do what persists). Grounding: `reborn_actions` (V029) carries the SAME 5 legacy
  lifecycle cols (validation_errors, review_feedback, review_attempts,
  rejected_at, queue_code) as reborn_tools (V071) + reborn_skills (V072);
  `parent_mission_id` already dropped by V064. The Action's distinctiveness = the
  `ActionShortCircuit` intent path (retrieval_source.rs:727 — "execute directly,
  no LLM, no fetch", returns `FetchForTurnResult::ActionShortCircuit`) + the
  `steps` JSONB 13-step-type model (tool_call/conditional/set_var/loop/return/
  evaluate/call_skill/try_catch/parallel/call_action/spawn_subprocess/wait/
  emit_event) driven by the retired `default.py` + `__execute_action__`.
  `action_short_circuit` is documented **"vestigial under Q2"**
  (orchestrator.rs:1738, orchestrator_lookup_impl.rs:198 "Drops the vestigial Q2
  fields") — the step-machine is already half-orphaned. Decisive: UNLIKE
  reborn_skills (V072, actively used by `DbSkillStore`), `reborn_actions` has NO
  dedicated store (no `PgAction`/`pg_action_store`) — the only INSERTs are raw
  SQL in tests + `retrieval_lookup_impl.rs:775` seed, NONE name the 5 legacy cols
  (all 6 specify only id/scope/name/description/class_code|validation_status|
  steps|allowed_tools), and the class-16 SELECT projection reads NONE of them →
  ZERO Rust readers/writers → NO paired Rust refactor + NO test changes (unlike
  V072's DbSkillStore refactor). `queue_code`'s CHECK auto-drops with the column
  (no explicit constraint drop, unlike V072's class_code CHECK widening).
  Deliverable: migration **V073** `reborn_actions_syntax` — 5 `DROP COLUMN IF
  EXISTS` (the 5 legacy); detailed comments explain the no-store/no-reader
  difference from V072 + the F6=A deferral of the step-machine. Verification:
  `cargo check -p brassclaw_pg` confirms the migration embeds cleanly via
  `refinery::embed_migrations!` (zero Rust touched → no clippy needed; DB
  integration tests skip locally — no Docker). NO dedicated Zenflow step exists
  for action(16) — the plan jumps HI.5 (skill, sort 36) → C.4.5.1 (recipe, sort
  37) → HI.7 (composition); C.4.5.6 tracked in subplan + mindmap only. Next:
  C.4.5.7 `spec`(12) — first of HI.8 memory/instruction classes
  (12/14/15/18/19/20 + docu(17)).

- **C.4.5.7 — memory/instruction classes (12/14/15/17/18/19/20) COMPLETE +
  shipped `ca8a12b7` (2026-09-03).** Fork LOCKED via ask_user (1 question):
  **F7=A** (batch all 7 uniform narrative classes into ONE slice C.4.5.7 with
  ONE migration V074; C.4.5.8–C.4.5.13 collapse into C.4.5.7 — minimal churn).
  Grounding: the 7 memory tables (reborn_specs V036/12, reborn_plans V038/14,
  reborn_summaries V039/15, reborn_docus V040/17, reborn_lessons V041/18,
  reborn_issues V042/19, reborn_notes V043/20) are uniform narrative memory
  components, each carrying the SAME 5 legacy lifecycle cols
  (validation_errors/review_feedback/review_attempts/rejected_at/queue_code);
  `parent_mission_id` already dropped by V064; all 7 `queue_code` cols are plain
  `TEXT` with NO inline CHECK (verified V036–V043, unlike reborn_actions V029).
  Decisive: the 5 legacy cols have ZERO Rust readers/writers — NO paired Rust
  refactor + NO test changes (unlike V072's DbSkillStore): the class
  `12|14|17..=20` Q1 gate (component_validator.rs:301
  `validate_soft_budget_named`) touches no DB col; retrieval SELECTs read
  id/class_code/prompt_uid/name/description/effective_content (none of the 5);
  `component_import.rs` (MemoryDoc→class-table migration) INSERT names only
  scope/name/description/content/content_hash/consumer_tags/intent_examples/
  source/validation_status; the only literal INSERT (validation_queue.rs:954 into
  reborn_notes) names only scope/name/validation_status; the legacy-col names
  elsewhere in .rs (similarity_checker/recipe_matcher/recipe_validator) are the
  RETIRING `MemoryDoc` struct (types/memory.rs confirms it is legacy, being
  replaced by these class tables) — NOT reads of these tables. Q1 GATE
  UNCHANGED — the catch-all `12|14|17..=20` soft-budget (10k) is correct for
  narrative memory content; these classes carry NO `{{ }}` placeholders
  (authored text, not assembled code) → no placeholder-grammar gate (unlike class
  10/13/22); narrative-formatting conventions (item b) + command-syntax
  references (item e) are docs-only (C.4.5.18). Deliverable: migration **V074**
  `reborn_memory_classes_syntax` — 7×5 `DROP COLUMN IF EXISTS` (35 statements);
  detailed comments explain the no-reader uniformity + the F7=A batching.
  Verification: `cargo check -p brassclaw_pg` confirms V074 embeds cleanly via
  `refinery::embed_migrations!` (zero Rust touched → no clippy needed; DB
  integration tests skip locally — no Docker). **Zenflow step `cbd206ef` (HI.8,
  sort 39) marked Completed** — HI.8's full scope (12/14/15/18/19/20 + extras=
  docu/17) is satisfied by V074 + the existing catch-all Q1 gate. Next: C.4.5.14
  (extensions 4–9 + ExtensionCatalogue 23 + `scaffold`(50)) → C.4.5.15–16 →
  C.4.5.17 composition → C.4.5.18 docs → C.4.5.19 green → resume C.5/C.6/C.7 → A.

- **C.4.5.14–C.4.5.16 — extensions (4–9, 23) + `scaffold`(50) COMPLETE +
  shipped `96250709` (2026-09-03).** Fork LOCKED via ask_user (1 question):
  **F8=A** (V072-style refactor now). Grounding: `reborn_extensions_unified`
  (V032, classes 4–9) was the LAST class table still carrying the 5 legacy
  lifecycle cols with an ACTIVE Rust reader —
  `brassclaw_extensions::unified_store::PgUnifiedExtensionStore` (the V072
  `DbSkillStore` case, NOT the V073/V074 no-reader clean-cleanup): the
  `UnifiedExtension` struct + `decode_row` (ordinals 16-20) + `SELECT_COLS` +
  `update_validation_status` + `wipe` all referenced them. `parent_mission_id`
  already dropped by V064; `queue_code` plain TEXT no inline CHECK (V032:121).
  Decisive: the extension-store `update_validation_status` +
  `ValidationStatusUpdate` struct are DEAD (never constructed/called — only the
  catalogue store's simpler `update_validation_status(scope,id,"validated")` is
  used by `seed_builtin_host.rs:277`); `validation_queue.rs` legacy-col refs are
  on central-queue rows (class 20), NOT `UnifiedExtension`;
  `docplan_dissector.rs:192` constructs `NewUnifiedExtension` (no legacy
  fields); INSERT/upsert already omitted the 5 cols. SIBLINGS ALREADY CLEAN:
  ExtensionCatalogue 23 (`reborn_extension_catalogues`, V053) created Phase C
  with NO queue-tracking cols (V053:9-11); scaffold 50 in `reborn_skills`
  (V072). So C.4.5.14 reduces to ONE table. Deliverable: migration **V075**
  `reborn_extensions_unified_syntax` (5 `DROP COLUMN IF EXISTS`) + paired
  `unified_store.rs` refactor (drop 5 `UnifiedExtension` fields, renumber
  `decode_row`/`SELECT_COLS`, shrink dead `ValidationStatusUpdate` to
  `{validation_status}`, simplify `update_validation_status` to SET only
  `validation_status`, drop `wipe`'s `review_feedback = NULL`); lifecycle
  centralised to `reborn_validation_queue` (V051). SCOPE (F8=A): DB-structure
  standardization ONLY — extension payload/class semantics (`payload` JSONB
  shape per `class` + `monty`-class projection to `RecipeStage`/`plan_library`)
  deferred to C.4.5.17 + C.5/C.6/C.7 retirement. Verification: `cargo check -p
  brassclaw_pg` (V075 embeds); `brassclaw_extensions` clippy clean (default +
  `--features postgres`); `composition --features skills-db --all-targets`
  clippy clean; default `composition` check clean. **Zenflow step `20e08a28`
  (HI.9, sort 40) marked Completed** — HI.9's full scope (catalogue 23 +
  extension variants 4–9 + scaffold 50) satisfied by V075 + already-clean
  V053/V072. Next: C.4.5.17 (composition system — IBS IS the composition
  system) → C.4.5.18 docs → C.4.5.19 both-configs-green → resume C.5/C.6/C.7
  → A.

- **C.4.5.17 grounding (IN PROGRESS, 2026-09-03).** The compose_orchestrator
  contract is clear from the C.2 seed (`seed_builtin_host.rs:560-720`): the seed
  already created the 3-component stack `ts-host-compose-orchestrator` (ToolSkill
  13, `tool_name="host.compose_orchestrator"`, params `[component_id,
  class_code]`) + `pc-host-compose-orchestrator` (PythonCode 22, body
  `composed = host.compose_orchestrator(component_id="{{vars.slot0}}")`) +
  `skill-host-compose-orchestrator` (Skill 1). The seed's contract:
  `host.compose_orchestrator(component_id, class_code)` is a `host.*` MethodCall
  → a Rust handler in `orchestrator.rs` that thin-calls the IBS
  `build_instruction` (fetch recipe, split rust vs orchestrator, resolve
  component-includes, bind variables, build `CdylibLoadDirective`s →
  `DynamicToolLoader`) → returns `{orchestrator_program, rust_inputs,
  recipe_hint, tier}` to Monty. Monty then runs the returned program directly.
  The subplan's richer predefined shape `{skills, steplist[{step_id,
  instructions, executable_code, tool_bindings}], rust_directives, variables}`
  is the target superset of the seed's simpler shape (`orchestrator_program` =
  {skills, steplist}, `rust_inputs` = rust_directives, `recipe_hint`+`tier` =
  variables+metadata). Current state: `BuildInstruction` (instruction_builder.rs:
  153) already partitions `rust_steps`/`orchestrator_steps` (Vec<IbsRecipeStep>);
  `build_instruction` (553) is Recipe-step-driven (parse step_link → select →
  partition). `orchestrator.rs` host.* dispatch (:765+) has resolve_intent/
  post_reply/fetch_component/resolve_component_by_name/validate_component/
  check_signals/regex_match/skill_list + the C.3 cdylib fallthrough — NO
  `compose_orchestrator`/`run_program` handler yet (comment :763 defers
  compose_orchestrator to this slice). `DynamicToolLoader::CdylibLoadDirective
  {tool_name, artifact_path}` (dynamic_tool_loader.rs:28) is explicitly
  documented as "built by the host.compose_orchestrator rewrite" — the
  rust_directives target. **FEASIBILITY RESOLVED (host.run_program, 2026-09-03):**
  the subplan says Monty 0.0.16 has NO exec/eval/compile; the precedent
  `scripting.rs::execute_code` (:519) needs the FULL execution context (llm,
  effects, leases, policy, context, capability_policies, persisted_state). The
  dispatch loop `execute_orchestrator` (orchestrator.rs:520) — where `host.*`
  MethodCalls land (the :765 match) — HAS all of that context IN SCOPE (thread,
  llm, effects, leases, policy, event_tx, pg_pool, dynamic_tools, etc.); the
  narrow handler arg-lists are a convenience, not a hard limit. The DIRECT
  precedent is `execute_tier_zero_channel` (orchestrator.rs:2095): it already
  runs each dynamic PythonCode step via `execute_code(step.body, thread, llm,
  effects, leases, policy, &fresh_ctx, &[], &{})` with a FRESH context per step
  (ISOLATION invariant — no vars shared between steps, only IBS-baked literals
  from `{{vars.slotN}}` substitution; persisted_state={}). So `host.run_program
  (code)` = a `host.*` handler that spawns a NESTED `execute_code(code, ...)`
  mirroring execute_tier_zero_channel's per-step call — FEASIBLE, no Monty-VM
  change, no new eval primitive. Nesting is safe: execute_code creates its OWN
  MontyRun + tracker (separate from the paused outer orchestrator MontyRun); it
  shares thread/llm/effects/leases. **STRUCTURE-SHAPE FORK LOCKED = Enhanced-C
  (2026-09-03):** composer returns BOTH a structured steplist AND a pre-assembled
  runnable form; the KEY REFINEMENT is the **Skills role**: the `skills` array is
  handed to Monty as a first-class array that sits in the orchestrator's
  namespace and is USED/UTILIZED WHILE Monty works through the task's steps.
  Skills carry the EXACT USAGE of Tools, so a steplist step does NOT need to
  contain that level of tool-call detail — steps stay high-level (`instructions`
  + `executable_code` + `tool_bindings`), and the granular "how to call each
  Tool" lives in the Skills array Monty consults on demand. Canonical
  `ComposedProgram { skills: Vec<SkillRef>, steplist: Vec<ComposedStep
  {step_id, instructions, executable_code, tool_bindings}>, rust_directives:
  Vec<CdylibLoadDirective>, variables: Map, assembled_program: String }`. The
  Rust `host.compose_orchestrator` handler: fetch recipe/component → IBS
  `build_instruction` (split rust/orchestrator) → resolve includes → bind
  variables ({{vars}} baked into executable_code) → build CdylibLoadDirectives
  (rust_directives → DynamicToolLoader, applied Rust-side before return) →
  collect referenced Skills → assemble steplist + assembled_program → return
  ComposedProgram (serialized to a Monty dict). **STILL OPEN (run path +
  slicing):** (1) does Monty run N `host.run_program(step.executable_code)`
  calls (iterate steplist, consult skills per step) OR one
  `host.run_program(assembled_program)` (steplist+skills as structural/ref
  context)? "working through the tasks steps" leans iterate; "run the returned
  orchestrator_program directly" (seed) leans single. (2) slicing: one coherent
  slice w/ per-part commits vs 17a-17e sub-slices w/ fork round-trips. **NEXT:
  ask these 2, then implement C.4.5.17.** **RUN-PATH FORK LOCKED = A
  (2026-09-03):** Monty iterates `composed.steplist`, consults
  `composed.skills[i]` for exact tool usage, and calls
  `host.run_program(step.executable_code)` ONCE PER STEP (N nested
  execute_code runs; fresh ISOLATION per step — mirrors
  execute_tier_zero_channel). **SLICING = A** (per user's repeated steer:
  one coherent slice, per-part commits, keep going past commits, no inter-part
  fork round-trips). All C.4.5.17 forks now locked (Enhanced-C structure + A run
  path + A slicing). **IMPLEMENTING.**

- **C.4.5.17 Part 1 SHIPPED `1e1db677` (2026-09-03):** new
  `brassclaw_engine::memory::composition` module — `ComposedProgram { skills,
  steplist, rust_directives, variables, assembled_program, tier }`,
  `ComposedStep { step_id, instructions, executable_code, tool_bindings }`,
  `SkillRef`, `RustDirective`, `ResolvedComponent`, `ComponentResolver` trait,
  + pure `compose_program(BuildInstruction, resolver, variables) ->
  ComposedProgram` (routes includes by class_code: 22->executable_code,
  1-3/13->skills, 0->rust directives; binds `{{vars.NAME}}`; populates
  per-step tool_bindings from the matching rust-channel step; dedupes
  skills/tools; concatenates assembled_program; derives tier from
  llm_call_required). 4 unit tests w/ a fixture resolver (deterministic-program,
  empty, unresolved-includes-skipped, skills-deduped); clippy clean.
- **C.4.5.17 Part 2 SHIPPED `c3112fef` (2026-09-03):** `host.run_program(code)`
  dispatch arm + `handle_run_program` in orchestrator.rs — spawns a NESTED
  `execute_code` (fresh `ThreadExecutionContext` + `persisted_state={}` per
  call; ISOLATION invariant, mirrors `execute_tier_zero_channel`:2127). Returns
  a Monty dict `{ok, return_value, stdout, error}` (ok=false + error on Err /
  classified failure / approval-gate pause). Renamed execute_orchestrator params
  `_policy`/`_gate_controller` -> `policy`/`gate_controller` (now consumed by
  the run_program arm). 577 brassclaw_engine tests green; clippy clean.
- **C.4.5.17 Part 3 grounding (IN PROGRESS, 2026-09-03 — open wiring fork):**
  `host.compose_orchestrator(component_id, class_code)` is DB-bound (needs the
  recipe's `step_descriptions`/`step_link`/`variable_patterns` to feed
  `build_instruction`). Findings: (a) the engine `Store` trait
  (`traits/store.rs:18`) has Thread/Step/Event/Project/Conversation ops but NO
  recipe loading — recipes live in composition's `PgRecipeStore`. (b) The
  engine's `retrieval_source.rs::fetch_recipe_split_result` (:809) IS the
  recipe-load + IBS-compile path: it SELECTs `reborn_recipes` (name, tier,
  wilson_lower, validation_status, step_descriptions, variants), computes
  llm_call_required (tier0_eligible: mature|candidate + validated + wilson>=0.70),
  matches the variant BY `step_link`, parses step_descs, calls `build_instruction`
  → BuildInstruction, then fetch_components_by_ids + substitute `{{vars}}` →
  `FetchForTurnResult{SplitResult}`. BUT it is keyed by `step_link`, while
  `compose_orchestrator` gets only `component_id` (+optional class_code) —
  **OPEN: variant selection without step_link** (resolve_intent returns a
  component_id, not a step_link, per the user's earlier lock). (c)
  `dynamic_tools: Option<&Arc<dyn DynamicToolPort>>` IS already plumbed into
  `execute_orchestrator` (param :536) + the dispatch loop — so CdylibLoadDirective
  application has a ready port; NO new cross-crate plumbing needed for the tool
  side. (d) The composition `OrchestratorLookup` bridge
  (`brassclaw_turns/.../orchestrator_lookup.rs:95`, impl
  `PgOrchestratorLookup` in composition) is the composition→loop bridge but is
  NOT plumbed into the engine `execute_orchestrator` dispatch params. **OPEN
  FORK (F17-E):** where does compose_orchestrator's composition logic live + how
  is the variant chosen? A = engine handler reuses `fetch_recipe_split_result`-
  style recipe fetch via pg_pool + picks the default (first) variant + calls
  `compose_program` + applies CdylibLoadDirectives via the already-plumbed
  `dynamic_tools` (thin engine-side wrapper over the IBS, NO new cross-crate
  trait plumbing); B = extend the composition `OrchestratorLookup` bridge with a
  `compose(component_id)` method (composition-side, has PgRecipeStore), plumb
  the bridge handle into execute_orchestrator, engine handler thin-calls it
  (architecturally cleaner, matches H.7/H.12, but new cross-crate plumbing);
  C = compose_orchestrator also accepts a `step_link`/`variant_key` arg (Monty
  passes the matched variant from resolve_intent) so it can reuse
  fetch_recipe_split_result verbatim. **NEXT: ask F17-E, then implement Part 3.**

## C.4.5.17 Part 3a+3b essence (shipped 6ce7de5a + this slice)

**F17-E LOCKED: WIRING=B, VARIANT=B.** VARIANT=B contract already done —
`IntentResolution` carries `step_link: Option<String>`; `handle_resolve_intent`
already returns `step_link` to Monty → Monty calls
`host.compose_orchestrator(component_id, step_link, user_input)`.

**Layering fact: `brassclaw_turns` does NOT depend on `brassclaw_engine`** → the
turns `OrchestratorLookup` trait is UNREACHABLE from the engine. Engine-side port
pattern = `DynamicToolPort`/`RetrievalSource` (in-engine trait, impl in
composition, plumbed as `Option<&Arc<dyn …>>` into `execute_orchestrator`).
`execute_orchestrator` has ONE call site (`loop_engine.rs:514`).

**Part 3a (shipped `6ce7de5a`):** new engine `CompositionPort` trait +
`CompositionPortError` (`executor/composition_port.rs`, manual boxed-future
`compose()`, no async_trait) + `compose_orchestrator` MethodCall dispatch arm +
`handle_compose_orchestrator` (thin-calls `port.compose`; degrades on
None/invalid-UUID/missing-step_link → `{ok:false,error}`; Ok →
`{ok:true,program:<ComposedProgram>}`). Plumbed: `ExecutionLoop.composition_port`
+ `with_composition_port`; `ThreadManager.composition_port` + `with_composition_port`
+ spawn-path `if let Some(port) = self.composition_port.clone() { exec_loop =
exec_loop.with_composition_port(port); }`. 5 handler unit tests (MockCompositionPort).
Both configs clippy-clean + tests green.

**Part 3b (this slice):** composition `PgCompositionPort` (new
`pg_composition_port.rs`) — owns `Arc<PgPool>`, impls `CompositionPort`.
Pipeline: recipe SELECT (scope) → tier0_eligible→llm_call_required → variant
match by `step_link` (`NoVariantMatch` if none) → `build_instruction` →
`capture_variables(user_input,user_input,…)` (§7.1) → collect include UUIDs +
rust tool_binding tool_ids → `lookup_component_class` + `fetch_components_by_ids`
(batched) → `MapComponentResolver` (sync, pre-populated) → `compose_program`.
Pure helpers `match_variant`/`component_item_to_resolved`/`MapComponentResolver`
+ 5 unit tests compile/run BOTH configs (ungated; DB struct gated `skills-db`).
`cdylib_artifact_path` always `None` (V071 dropped the col; class-0 tools carry no
prompt text) → `RustDirective.artifact_path` empty until C.5/C.6 loader. Both
configs clippy-clean + tests green.

**WIRING DEFERRED to C.5/C.6 (driver):** `ThreadManager::with_composition_port`
has NO external caller — nor do `with_pg_pool`/`with_dynamic_tools`. Composition's
`build_reborn_runtime` does NOT construct `ThreadManager`/`ConversationManager`/
`MissionManager` (they're engine-internal, built inside the
turns/agent_loop/`brassclaw_reborn` stack). The active production Tier-0/Tier-1
path is the TURNS `PgOrchestratorLookup` bridge (wraps engine
`TierZeroOrchestrator::run_tier_zero`), NOT the engine Monty VM
`execute_orchestrator` host-call path. So `PgCompositionPort` is constructed +
tested but NOT yet injected into `ThreadManager` — wiring is inert until the
C.5/C.6 driver activates the engine Monty VM host-call path (the user confirmed
the driver lands in C.6/C.7). `#![allow(dead_code)]` covers the window. This is
"what persists" per the user's steer.

**Part 4 (shipped `1fdcadfe`):** refined the
`seed_host_compose_orchestrator` 5-component stack to the composed-program
contract. Tool: `compose_orchestrator(component_id, step_link, user_input)` →
`{ok, program:{skills, steplist, rust_directives, variables, assembled_program,
tier}}`; param_schema/template now carry component_id+step_link+user_input
(dropped the stale `class_code`). ToolSkill `ts-host-compose-orchestrator`:
content rewritten — iterate `program.steplist`, consult `program.skills` for
exact tool usage, run each step's `executable_code` via `host.run_program`;
`rust_directives` carried for the cdylib loader (C.5/C.6), NOT executed by the
orchestrator; `{ok:false}` → degrade to Non-Matching-Mode. PythonCode
`pc-host-compose-orchestrator`: the per-step run path (fork A) — compose via
`{{vars.component_id}}/{{vars.step_link}}/{{vars.user_input}}` slots, then
`for step in program["steplist"]: host.run_program(step["executable_code"])`.
Skill body + recipe `step_descriptions` (step 0 compose / step 1 per-step run)
aligned; the retired "one continuous program" wording is gone. No test
references the seed fields → content-only change. Both configs clippy-clean.

**Part 5 (closing):** both-configs green — composition default + skills-db
clippy-clean; engine clippy-clean (cached); engine `--lib` 582 passed;
composition skills-db `--lib` 694 passed (incl. the 5 Part-3a handler tests +
5 Part-3b pure-helper tests). C.4.5.17 COMPLETE; Zenflow step `38` (HI.7) →
Completed. Next: C.4.5.18 (architecture docs d/e/f1-f8/g/h/i) → C.4.5.19
(both-configs green + mark C.4.5 done) → resume C.5/C.6/C.7 → A.

**C.4.5.18 — architecture-docs pass (d05…d10 shipped).** Doc-only;
grounded every claim against shipped source/migrations before committing.
- **d01** `01-architecture-overview` (`41768b63`) + **d13** `13-orchestrator`
  full-rewrite (`ff265c0d`) + **d04** `04-ibs` (`29bc7de3`) — prior portion.
- **d05** `05-skills-system` (`82cfa990`): §4 → composition-system model
  (selection intent-driven + exact UUIDs via `host.resolve_intent`→
  `host.compose_orchestrator`; retired `default.py` keyword-scoring gone);
  §4.3 skills-as-first-class-array — `program.skills: Vec<SkillRef{id,class_code,name,body}>`
  Monty consults while stepping, each skill carries exact tool usage so a
  steplist step need only name the approach + carry `executable_code`; Monty
  does NOT bake skills into a static prefix. ToolSkill→`rust_directives`
  (orchestrator never sees the body). De-staled §6/§7 + header.
- **d06** `06-tools-system` FULL-REWRITE (`c2c3c55f`) → f5 Rust-Executioner
  model: Executioner=muscle (precompiled Tools class 0 + ToolSkills class 13,
  executes on call, no sequencing); Orchestrator reaches Tools via builtin
  `host.*`/`builtin.*` + composed `rust_directives` (cdylib via C.3
  `DynamicToolLoader`, application deferred C.5/C.6). Data model V030+V071
  (`capability_id`, dropped `cdylib_artifact_path`). §4a orchestrator-command-
  driven rule + 4 exceptions (stop-signal, budget hard-stops, sandbox refusal,
  approval-gate) — the ONLY autonomous Executioner actions; everything else is
  Orchestrator-command-driven.
- **d14** `14-validation-queue` (`d65d4390`): discovered queue/store/q1 SHIPPED
  V051 (table+indexes+`ValidationQueueStore`+`run_q1_validation`); 5 legacy
  cols DROPPED V072/V073/V074/V075; `reborn_python_code` V052 +
  `reborn_extension_catalogues` V053 created without legacy cols. Graduation
  trigger+`last_graduation_at` NOT shipped (Phase N). Added §4b f8 per-class
  Q1 criteria table (grounded `component_validator.rs:95-325`, PH markers for
  placeholder-grammar classes) + common-syntax placeholder grammar note +
  system-authored Q2-bypass-not-Q1 note. De-staled §5/§6/§7.
- **d09** `09-sempai-kohai` (`171ae8f7`): discovered `reborn_basic_prompt_store`
  SHIPPED V063 (NOT V055/V056); `PgBasicPromptStore`+`mark_stale`; interceptor
  in `brassclaw_agent_loop`. Added §4.0 f7 Kohai duties (without Sempai =
  Routing: sole execution authority, iterate steplist, consult skills array,
  `host.run_program` per step, assemble every prompt; with Sempai =
  Rerouting: same but runs Sempai-adjusted prompt, does NOT propose) +
  Sempai duties (review/adjust outgoing prompt + propose components, never
  write production tables). Added §4.5 f8 new-component-creation loop
  (Observe→Propose draft to Q1→Q1 per-class criteria→Q2 graduation
  `mark_stale`→Retrieve). De-staled §4.4/§5/§6/§7.
- **d10** `10-prefix-base-prompt` (this portion, uncommitted): f6 LLM-prompt-
  creation/Prefix-System. Rewrote to shipped V063 state + de-staled retired
  default.py/RecipeStage/IBS-build_instruction. CRITICAL accuracy corrections
  after grounding vs source: shipped per-turn mechanism =
  `loop_driver_host`→`SystemBundleSource::get_system_bundle` PREPEND (not a
  `base-prompt` placeholder-substitution — that is the §0.13 SPEC refinement,
  marked planned). `mark_stale` IS wired (from `validation_queue::approve` on
  Q2). Fingerprint short-circuit NOT shipped (future opt; Phase K.1 always
  writes). Pre-warm targets `sempai_gateway.stream_model` (`sempai_model`
  profile), 60s/caller rate-limit. `kv_cache_optimised` lives on
  `TokenAccountingSnapshot` (nested in `CapturedPrompt.token_accounting`).
  Real symbols: `do_assemble_bundle`/`do_format_bundle`/`get_system_bundle`/
  `list_prefix_entries`/`regenerate_prefix`/`PREFIX_NAME_BASE_PROMPT`/
  `COMPONENT_TABLES`/`class_label` (NOT the stale `do_reassemble`/
  `reassemble_base_prompt`/`KEY_BASE_PROMPT` names). Bundle format
  `## {class_code}:{prompt_uid}  {class_label}  "{name}"` + appended Sempai
  Response Schema JSON. V063 also adds `brassclaw_forensic_packets.component_uuid`
  (§0.23.7) + validation-improve idle settings on `reborn_monty_vm_settings`
  (§0.23.8: `validation_idle_threshold_minutes`/`validation_improve_start_hour`/
  `validation_improve_enabled`) — the shipped hook for the Sempai idle-time
  self-optimization loop.

- **d02** `02-intent-system` (this portion): f1 Intent-Matching-System rewrite.
  De-staled "today vs v3" → "shipped vs pending"; grounded vs
  `intent_system.rs` + `orchestrator.rs::handle_resolve_intent`. Shipped facts
  corrected: `IntentResolution::Match` DOES carry `step_link: Option<String>`
  + `component_name: String` (V054 + LEFT JOIN on `reborn_actions`,
  security-scoped FIND-P6-05); `class_label` HAS 22/23 arms; `FetchForTurnResult`
  has all 4 variants (`Components`/`Disambiguation`/`ActionShortCircuit`/
  `SplitResult`); `host.resolve_intent` shipped (C.2) returning JSON
  `{status: match|disambiguation|no_match|error, …}` to Monty; `seed_intent_input`
  shipped (auto-seed on validation via `retrieval_lookup_impl.rs` + WebUI store
  `pg_intent_inputs_store.rs`, carries `step_link` FIND-NEW-03);
  `record_disambiguation_choice` returns `Match{step_link:None}` (FINDING A —
  caller re-fetches); `purge_component_inputs` shipped; `DbLessFallback`
  removed. Pending: C.5/C.6 driver activates the engine VM host-call path in
  prod (today dormant; active Tier-0/Tier-1 path = TURNS `PgOrchestratorLookup`
  bridge); WebUI disambiguation UX; Phase J `intent_examples` formalization.
  Retired `default.py` references → Monty. Migration filenames confirmed:
  `V028__reborn_intent_inputs.sql` + `V054__reborn_intent_inputs_step_link.sql`.

- **d03** `03-recipe-system` (this portion): rewrite to shipped state.
  Grounded vs `pg_recipe_store.rs` + `recipe.rs` + migrations. Shipped facts
  corrected: `RECIPE_SELECT` is now **34 cols** (indices 0–33) — the three V050
  authoring cols (`step_descriptions`=31, `variants`=32, `dependency_registry`=33)
  appended after the 31-col base; `decode_recipe_row` reads `row.get(0..=33)`;
  `INSERT` writes them at `$14/$15/$16`. `Recipe` struct carries
  `variants: Vec<RecipeVariant>` + `step_descriptions` + `dependency_registry`
  (raw JSONB); `RecipeVariant` has `description: Option<String>` (Phase HI) +
  `step_link`. **CRITICAL**: `reborn_recipes` was NOT touched by V072–V075 — the
  5 legacy queue cols (`validation_errors`=22/`review_feedback`=23/
  `review_attempts`=24/`rejected_at`=25/`queue_code`=26) are STILL PRESENT
  (V072–V075 dropped them only from skills/actions/memory-classes/
  extensions_unified). Their drop + decoder re-index = **Phase N (V076+)**,
  still pending. V066 widened the `source` CHECK on `reborn_tools`/
  `reborn_skills` ONLY — `reborn_recipes` never had a source CHECK, so
  `'system'` works for the C.2 seeder. RETIRED the stale agent-loop `RecipeStep`
  stage-enum / `RecipeStage`-stub framing (C.1 retired the step machine; the
  loop now uses `TierZeroStep`/`TierZeroExecutionStage`). Rewrote §4 behavior to
  the Monty `host.resolve_intent` → `host.compose_orchestrator(component_id,
  step_link, user_input)` → composition system (`compose_program`/
  `PgCompositionPort`) splits into `rust_directives` (cdylib, C.5/C.6) +
  per-step orchestrator program + **skills array Monty consults while stepping**
  → `host.run_program` per step. Added the production-path note: Tier-0 active
  via turns `PgOrchestratorLookup` bridge; engine Monty VM `execute_orchestrator`
  host-call path wired at host-call layer but VM dormant in prod (no
  `ThreadManager`/`ConversationManager` in `build_reborn_runtime`) → C.5/C.6
  driver activates it. Migrations: V033 create, V046 Solution Override cols,
  V050 authoring cols, V061/V064 registry touch-ups.

- **d07** `07-pythoncode-system` (this portion): rewrite from "v3-only, does
  not exist" → **shipped**. Grounded vs V052/V069 + `pg_python_code_store.rs`
  + `component_validator.rs` + `retrieval_source.rs` + `intent_system.rs`.
  Shipped facts: V052 `reborn_python_code` (class 22, final authoritative
  shape — no 5 queue cols, validation_status stays, source CHECK incl
  'system', prompt_uid seq, dependency_registry at creation, 6 indexes);
  V069 adds `includes JSONB NOT NULL DEFAULT '[]'` (`Vec<Uuid>` the composer
  inlines into `{{component_name}}` placeholders); `pg_python_code_store.rs`;
  class-22 validator arm uses `Generic(GenericComponent)` + calls
  `validate_python_code_body` (FIND-AUDIT-12 scan) + `validate_python_code_placeholders`
  (C.4.5.2 placeholder grammar via shared `validate_placeholder_grammar` +
  includes non-nil Fork 2-B=B); class-22 retrieval arms in BOTH
  `fetch_for_consumer` (UNION ALL ~601-606) + `fetch_component_by_id` (~1096)
  + `class_code_to_table` (22,"reborn_python_code","content" ~1663);
  `class_label` 22 => "python_code" (~289) + legend 21/22/23/50 (~264).
  Placeholder kinds: `vars.NAME`/`vars.slotN`/`user_input`/`component_name`.
  CODE FIX: the hard-error message in `validate_python_code_body` still said
  "use __execute_action__ for host access" — RETIRED in C.1 → changed to
  "use host tool calls (host.<tool>(...)) for host access instead" (test
  only asserts `contains("import os")`, safe; 9 class22 tests green; engine
  clippy clean). Retired `__execute_action__`/`__check_budget__` refs in doc
  → `host.run_program` + `host.<tool>(...)`. Pending: Phase N snippet→component
  gate logic + boot-integrity; Phase I/N referential placeholder↔include
  matching; C.5/C.6 VM driver; WebUI authoring route.

- **d08** `08-actions-system` (this portion): rewrite — **Actions are
  vestigial.** Grounded vs V029/V073 + `orchestrator.rs` FetchForTurnResult +
  retrieval_source class-16 projection. Shipped facts: `reborn_actions` (V029)
  table live; V073 (C.4.5.6) DROPPED the 5 legacy lifecycle cols
  (validation_errors/review_feedback/review_attempts/rejected_at/queue_code) +
  auto-dropped queue_code CHECK; parent_mission_id dropped by V064.
  `FetchForTurnResult::ActionShortCircuit { component_id, name }` is a SHIPPED
  variant + `PkrAssemblyResult.action_short_circuit/action_component_id/
  action_name` but documented "vestigial under Q2". The class-16 SELECT
  projection reads (id, class_code, prompt_uid, name, description,
  effective_content, override_prompt_creation, steps, allowed_tools) — NONE of
  the dropped cols. **NO `pg_action_store.rs`/`PgAction`** — only raw SQL
  INSERTs in tests + retrieval_lookup_impl.rs seed. `source` CHECK =
  (authored/extracted/migrated/imported) — NO 'system' (V073 didn't widen;
  V066 widened only tools+skills) → system Actions CANNOT be seeded today.
  `override_prompt_creation` DEFAULT true (Actions default to Solution
  Override = LLM path). CRITICAL: the step-machine executor
  (`default.py::execute_action_procedure` + `_execute_action_steps` + the
  `__execute_action__`/`__execute_code_step__`/`__execute_actions_parallel__`
  meta-primitives) is RETIRED (default.py retired → Monty; `__execute_action__`
  removed in C.1) → NO live no-LLM Action execution path today. The no-LLM
  deterministic pattern now lives in Tier-0 Recipes (TierZeroOrchestrator,
  active via turns PgOrchestratorLookup bridge) + composition system
  (host.compose_orchestrator→host.run_program, VM-dormant pending C.5/C.6).
  Per F6=A, the step-machine retire-vs-reformulate fate DEFERRED to C.5/C.6/C.7;
  V073 did only the DB cleanup that persists regardless. Retired all
  default.py/__retrieve_docs__/__llm_complete__/__assemble_prior_knowledge__/
  __list_skills__/working_messages/step-0-shim framing. Hard limits 256KB/500
  steps/50 allowed_tools; recursion depth 5/1000-step budget; SEC-08
  spawn_subprocess via host-runtime sandbox only — retained as spec.

- **d11** `11-retrieval-system` (this portion): rewrite — **`PostgresSource`
  is the ACTIVE production retrieval backend** (the doc's "RamSource active /
  PostgresSource not wired" §6 table was STALE). Grounded vs
  `retrieval_source.rs` + `retrieval_lookup_impl.rs` +
  `orchestrator_lookup_impl.rs` + `runtime.rs:2556-2611`. Shipped facts: the
  `RetrievalSource` trait (`fetch_for_consumer` keyword-scan + `fetch_for_turn`
  intent-first, overridden by PostgresSource). `ComponentItem` class_code range
  = 0–23, 50 (incl 22 python_code, 23 extension_catalogue). `ComponentScope`
  4-part tenant/user/agent/project. `FetchForTurnResult` ALL 4 variants shipped
  (Components/Disambiguation/ActionShortCircuit-vestigial/SplitResult-IBS).
  `PostgresSource::fetch_for_consumer` = single UNION ALL across ALL validated
  class tables 1–23 (PERF-05), each sub-SELECT SEC-01-gated
  (`validation_status='validated' AND '05:validator' != ALL(consumer_tags) AND
  $consumer_tag = ANY(consumer_tags)`), ORDER BY (class_code, prompt_uid),
  token-budget-truncated whole-rows (never split). Class 22+23 BOTH in the
  UNION + `fetch_component_by_id` arms + `class_code_to_table` (shipped);
  class 0 (tools) excluded (no prompt text — reached via ToolSkills).
  `fetch_for_turn`: `resolve_intent` Match→fetch_component_by_id (atomic score
  incr PERF-03/SEC-05)→Components; Disambiguation→Disambiguation;
  NoMatch/Err→full-scan fallback. `RamSource` = keyword-over-Store,
  engine-internal, **DORMANT in prod** (ThreadManager/ExecutionLoop not
  constructed by build_reborn_runtime; no external callers) → deleted Phase K.3.
  Production wiring: `PgRetrievalLookup(PostgresSource)` = the turns
  `RetrievalLookup` slot (`runtime.rs:2562-2570`, skills-db+pg_pool);
  `PgOrchestratorLookup(TierZeroOrchestrator+PgThreadEngineStore+
  TierZeroEffectExecutorBuilder+TierZeroLlmGuard-always-erroring)` =
  `runtime.rs:2585-2608` = ACTIVE Tier-0 prod path (skills-db off → both None
  → NoOrchestrator → Tier-2 degrade). Monty reaches retrieval via
  `host.resolve_intent` + `host.fetch_component(uuid,class_code)` (C.2). Retired
  default.py/__assemble_prior_knowledge__/__retrieve_docs__/working_messages/
  do_reassemble framing → Monty + `do_assemble_bundle`/`get_system_bundle`.
  §5 relations updated to Monty/host-calls + SplitResult→IBS +
  ActionShortCircuit→vestigial + base-prompt via
  SystemBundleSource::get_system_bundle. §6 shipped-vs-pending; §7 LLM summary.
  Wire-then-delete: PostgresSource already wired → Phase K.3 = pure deletion
  (RamSource + retrieval_dbless + handle_retrieve_docs + retrieve_context).

- **d12** `12-agent-loop` (this portion): rewrite — **the canonical pipeline
  IS the production turn driver** (the doc's "skeleton / not the production
  driver / DRIVER-GAP / RecipeStage stub / Model A engine path = production
  default.py" framing was STALE). Grounded vs
  `brassclaw_agent_loop/src/executor/{canonical,pipeline,recipe,tier_zero}.rs`
  + `brassclaw_turns/src/run_profile/{driver,host,orchestrator_lookup,
  retrieval_lookup}.rs` + `brassclaw_reborn/src/{planned_driver,
  loop_driver_host}.rs` + `brassclaw_engine/src/executor/{loop_engine,
  tier_zero_orchestrator}.rs`. Shipped facts: production path = turns trusted
  runner → `AgentLoopDriver::run` (driver.rs:88) → `PlannedDriver::run`
  (planned_driver.rs:110, holds `Arc<CanonicalAgentLoopExecutor>` + opaque
  `LoopFamily`) → `executor.execute_family(family,host,state)` →
  `DefaultExecutorPipeline::execute` (canonical.rs:20). Host =
  `RebornLoopDriverHost` (loop_driver_host.rs:1890). Pipeline stages
  (pipeline.rs:30-43): budget/input/recipe/**tier_zero**(TierZeroExecutionStage,
  NEW)/prompt/interceptor/model/reply_admission/assistant_reply/capabilities/
  stop/exit; CheckpointStage = inline helper. `AgentLoopDriverHost` (host.rs:2292)
  = **15 ports** now (orig 13 + `LoopRetrievalPort`+`LoopOrchestratorPort` v3
  opt-in, mirroring LoopRecipePort/NoRecipeLookup). `RecipeStep` = 2 variants
  (Continue Tier1/2 + TierZero Tier-0 no-LLM) — NOT a stub. `RecipeStage` (H.9)
  wired live: SEC-02 clears stash at start; when RetrievalLookup wired +
  last_user_text present → `fetch_for_turn` vs PostgresSource (resolve_intent +
  SEC-01 fetch) → stash recipe_hint(orchestrator_items)+recipe_rust_context
  (rust_items); returns TierZero (Wilson threshold crossed, no LLM) or Continue;
  retrieval errors soft-fail. `TierZeroStep` = Reply(skip PromptStage/ModelStage
  → assistant_reply)/Degrade(fall through). canonical.rs H.10 branch (97-128):
  recipe → Continue → prompt/model; TierZero → tier_zero → Reply(break 'turn to
  assistant_reply)/Degrade(→ prompt). Tier-0 = TierZeroExecutionStage →
  LoopOrchestratorPort::run_tier_zero → PgOrchestratorLookup →
  TierZeroOrchestrator::run_tier_zero → execute_tier_zero_channel (Rust
  deterministic, no LLM). Tier-1 = run_step_zero prior-knowledge injection.
  Tier-2 = full LLM via ModelStage. **Engine Monty VM path (ExecutionLoop::run
  loop_engine.rs:456 → execute_orchestrator :514) = DORMANT in prod** (no
  external caller constructs ThreadManager; build_reborn_runtime doesn't) →
  activated C.5/C.6 as composed-program runner host.run_program (Orchestrator/
  Executioner split, Monty drives Rust via host.<tool>(...)). Retired
  default.py/__llm_complete__/__assemble_prior_knowledge__/__retrieve_docs__/
  working_messages/DRIVER-GAP/RecipeStage-stub-structural-debt framing. §5
  relations → 13-orchestrator (not -default-py) + do_assemble_bundle +
  16-kernel-composition. §6 shipped-vs-pending; §7 LLM summary.

- **d15** `15-component-catalog` (this portion): rewrite — **classes 22/23
  SHIPPED** (doc framed them as "v3 target/planned V052/V053" + wrong migration
  numbers V057/V059 + retired `do_reassemble`). Grounded vs retrieval_source.rs
  + intent_system.rs:265 + component_validator.rs + interceptor_config_service.rs
  + migrations V027-V075. Shipped facts: `class_label` authoritative integer
  dispatch (intent_system.rs:265): 21=>"recipe", 22=>"python_code",
  23=>"extension_catalogue", 50=>"scaffold". `doc_type_to_class_code`
  (retrieval_source.rs:1449) = legacy RamSource keyword path (DocType→class,
  Skill→3) — dormant, deleted Phase K.3. `fetch_for_consumer` = 14-sub-select
  UNION ALL (PERF-05) incl class 22+23 arms SHIPPED. `fetch_component_by_id`
  arms 1-3/4-9/10|50/12-21/22/23 SHIPPED. `class_code_to_table` incl 22/23.
  `dependency_registry` (JSONB) on recipes(V050)+python_code(V052)+catalogues
  (V053) ONLY — NOT "all 13 tables V055" (doc was WRONG). source CHECK: tools+
  skills widened to incl 'system' (V066, NOT V057); python_code(V052)+
  catalogues(V053) incl 'system' from day one; tool_skills(V037)+recipes(V033)
  have NO CHECK (any value incl 'system'); actions(V029) CHECK
  authored/extracted/migrated/imported — NO 'system' (system Actions cannot be
  seeded). Legacy 5 lifecycle cols (validation_errors/review_feedback/
  review_attempts/rejected_at/queue_code): DROPPED V070-V075 from
  tools(V071)/skills(V072)/tool_skills(V070)/actions(V073)/memory-classes-12-20
  (V074)/extensions_unified(V075); python_code/catalogues NEVER had them;
  **reborn_recipes STILL retains them — Phase N (V076+) pending** (NOT "V059").
  V071 also dropped tools' cdylib_artifact_path + added capability_id. Retired
  `do_reassemble` → `SystemBundleSource::get_system_bundle`/`do_assemble_bundle`.
  Taxonomy table: 22/23 → "v3-shipped"; +V0NN cleanup-migration annotations.
  FINDING B retained (DocType deprecated/frozen; integer-only dispatch; no
  weight arms — §0.11 historical only). §6 shipped-vs-pending (next migration
  V076 = Phase N recipes legacy-col drop + decoder re-index); §7 LLM summary.

- **d16** `16-kernel-composition` (this portion): a newer doc, largely accurate
  but had stale `do_reassemble` references + a §6 "Today vs v3" table framing
  shipped work as future. Targeted edits (no full rewrite): (1) interceptor
  section — retired `do_reassemble` → `do_assemble_bundle` /
  `SystemBundleSource::get_system_bundle`; (2) "Composition → Retrieval/prefix"
  relation — `PostgresSource` (Phase E.0 SHIPPED, active prod backend via
  `PgRetrievalLookup`) + `PgBasicPromptStore` (V063 SHIPPED); clarified
  `RamSource`(`PgMemoryDocStore`, keyword-over-Postgres) engine-internal/dormant
  → deleted Phase K.3; (3) §6 table → "Status — shipped vs. pending" matching
  the other docs: PostgresSource/PgBasicPromptStore/LoopRetrievalPort+
  LoopOrchestratorPort(15 ports)/ValidationQueueStore(V051)+Q1/composition
  facades+PgRetrievalLookup/PgOrchestratorLookup = all SHIPPED; only RamSource
  deletion (Phase K.3) + Prefix Tab routes pending. Reinforced "kernel is not a
  v3 migration target — v3 adds subsystems *inside* the existing authority
  model (Q1 queue, DB-row prefixes, SEC-01 validated gate)".

- **d16 §6 row fix** (this portion): caught that the d16 §6 row I wrote
  ("Prefix Tab routes under the same stack" = Pending) was WRONG — the Prefix
  Tab is shipped. Fixed to "Prefix Tab routes (`/api/webchat/v2/prefixes`) run
  under the same [security] stack" = Shipped.

- **d17** `17-webui-prefix-tab` (this portion): the doc was grounded against
  an OLDER layout where the base-prompt compile flow lived under
  `interceptor/reassemble|prewarm` routes (`do_reassemble`/`reassemble_base_prompt`/
  `prewarm`/`build_snapshot`, V056, "Prefix Tab = Phase K.1 target, not yet
  implemented"). GROUNDING found the Prefix Tab is **FULLY SHIPPED** (backend +
  SPA UI): routes `/api/webchat/v2/prefixes` (GET list, `list_prefixes:1366`)
  + `/api/webchat/v2/prefixes/{name}/regenerate` (POST, `regenerate_prefix:1387`)
  (descriptors.rs:74-79,943,957); service `do_assemble_bundle:193`/
  `get_system_bundle:334`/`snapshot:346`/`list_prefix_entries:397`/
  `regenerate_prefix:442`; store `PgBasicPromptStore` + `reborn_basic_prompt_store`
  **V063** (NOT V056) — `get_for_scope:108`/`store:151`/`mark_stale:208`/
  `compute_fingerprint:257`/`minimal_base_prompt_fallback:307`/crate
  `get_system_bundle:285`; SPA `prefix` route (routes.js:51, settings-schema.js:17),
  `usePrefixes` hook, `fetchPrefixes:176`/`regeneratePrefix:179` (settings-api.js),
  i18n prefix.* (en.js:1090-1100). `do_reassemble` has ZERO live callers in
  crates/ (fully retired/renamed). Targeted de-stale (not a full 460-line
  rewrite): header grounded-in block → current symbols+line numbers+V063;
  §1 Purpose "must be shifted"→"shipped"; §3.3 heading + a symbol-rename note
  (do_reassemble→do_assemble_bundle, reassemble_base_prompt→get_system_bundle,
  prewarm→regenerate_prefix, build_snapshot→snapshot) covering the remaining
  §3.3 body details; §3.3 storage paragraph brassclaw_config→reborn_basic_prompt_store
  V063; §3.4 "v3 Prefix Tab target (Phase K.1)"+V056→"Prefix Tab (shipped)"+V063+
  shipped routes; §6 "Today vs v3"→"Status — shipped vs. pending" (Prefix Tab/
  routes/store/mark_stale/placeholder-substitution/18 tabs = SHIPPED; only
  SKILL.md export + more prefixes PENDING); §7 LLM summary → shipped framing.
  PENDING: SKILL.md export (item 5.1, no endpoint); additional prefixes beyond
  base-prompt.

- **README** `docs/agents-v3/README.md` (this portion): the index was STALE.
  De-staled: preamble "v3-oriented: (a) today, (b) v3 adds"→"v3-grounded: (a)
  shipped, (b) pending"; structure-convention point 6 "Status: today vs.
  v3"→"Status — shipped vs. pending"; taxonomy table rows 06 (V057→V071
  capability_id + dropped cdylib_artifact_path/5 legacy cols), 07 (V059→shipped
  V052/V069 placeholder-grammar gate), 09 (base-prompt substitution Phase K.1→
  shipped + f8), 10 (V056/do_reassemble→V063/do_assemble_bundle/PgBasicPromptStore),
  11 (INVERTED RamSource-current/PostgresSource-dormant → PostgresSource ACTIVE
  prod/RamSource dormant Phase K.3 + class 22/23 shipped), 12 (13-port/
  DRIVER-GAP/RecipeStage-stub → 15-port/real RecipeStage/canonical pipeline IS
  prod driver via PlannedDriver/engine VM dormant C.5/C.6), 13 (default.py
  current production → Orchestrator/Executioner split, default.py retired),
  16 (Goal 2 partial → done, Postgres always + shipped subsystems), 17 (V056/
  do_reassemble/not-yet-implemented → Prefix Tab SHIPPED V063 + prefixes routes
  + SPA UI; SKILL.md export pending).

- **C.4.5.19 DONE / C.4.5 COMPLETE** (this portion): both-configs clippy-green
  gate PASSED — `cargo clippy -p brassclaw_engine -p brassclaw_reborn_composition
  --all-targets -- -D warnings` clean (default 33s) AND
  `--features brassclaw_engine/skills-db,brassclaw_reborn_composition/skills-db`
  clean (40s); + `brassclaw_extensions --features postgres` + `brassclaw_skills`
  clean (5.6s). 0 warnings all. DB-schema standardisation verified per-slice
  V066–V075 (each embeds via `refinery::embed_migrations!("migrations")`;
  `brassclaw_pg` compiles). Disk was 14Gi/93% (above clean threshold) but
  C.4.5.18 was docs-only → incremental no-op clippy (no recompile needed).
  Subplan C.4.5.18/19 lines + "Remaining" line marked DONE; saved_plan Step C
  block got a "C.4.5 COMPLETE (2026-09-03)" summary. **Zenflow step `94a810b6`
  (HI.10/C.4.5.18-19) marked Completed.** C.4.5.0–C.4.5.19 all DONE → **C.4.5
  COMPLETE.** Next: resume **C.5** (basic-mode orchestrator script — receive
  input → `host.resolve_intent` → dispatch; Match → `host.compose_orchestrator`
  + run assembled recipe program; No-match → prompt-assembly + `host.kohai_complete`
  → answer → `host.post_reply` → save-history → kohai/sempai).

### C.5 grounding (2026-09-03, post-compaction portion)

**C.4.5 COMPLETE → resume C.5.** Grounded the C.5 reality against live source
(saved_plan Step C block lines 5948-5972 = authoritative; the
`subplan_problem_stepC_of_saved_plan_to_v3.md` is the OLD test-rig subplan, NOT
C.5 detail; `subplan_problem_stepC_model_a_retirement…` is "to be rewritten to
match C.1-C.7"):

- **Host-callable surface (executor/orchestrator.rs `execute_orchestrator`
  dispatch, :634-862)** — WIRED: `FINAL`, `__llm_complete__`, `__check_signals__`,
  `__emit_event__`, `__save_checkpoint__`, `__transition_to__`, `__retrieve_docs__`,
  `__check_budget__`, `__log_budget_warning__`, `__get_reduction_rules__`,
  `__get_actions__`, `__list_skills__`, `__record_skill_usage__`, `__regex_match__`,
  `__validate_component__`, `__fetch_component__`, `__resolve_component_by_name__`;
  C.1 `host.*` arms: `resolve_intent`(:766), `post_reply`(:776), `fetch_component`,
  `resolve_component_by_name`, `validate_component`, `check_signals`, `regex_match`,
  `skill_list`; C.4.5.17 `run_program`(:822), `compose_orchestrator`(:845); C.3
  dynamic-tool fallthrough (:856). **NOT wired:** `kohai_complete` (only a comment
  at :764), `save_history` host arm (absent — "host-save-history" is a RECIPE
  cl.21, not a host fn). `__assemble_prior_knowledge__` handler RETIRED (H8.4) →
  pub fn `assemble_prior_knowledge_with_hint` (:1974) — NOT a host fn.
- **SUMMARY CLAIM RECONCILED:** the prior summary's "shipped slices 9-12
  (host.kohai_complete `e6e65da5` / host-save-history `35c87c52` /
  host-assemble-prior-knowledge `954a4e84` / host-non-match-llm-answer
  `c256702d`)" are NOT in the live tree — those commit hashes are absent from
  `git log`, and the arms don't exist. **Live tree is authoritative:** those
  arms were never actually wired (the C.2 subplan confirms `host.kohai_complete`
  handler = "deferred (new logic)"; `host-save-history`/`host-non-match-llm-answer`
  are seeded RECIPES, not host fns).
- **Driver reality (per C.2 subplan + portion-126 finding):** `execute_orchestrator`
  (executor/orchestrator.rs:520) is **Model-A / DORMANT** — its sole caller is
  `ExecutionLoop::run` (loop_engine.rs:514), and `ThreadManager::with_*` builders
  have NO external callers; composition `build_reborn_runtime` does NOT construct
  `ThreadManager`. Active prod driver = canonical.rs stage pipeline
  (RecipeStage→TierZeroExecutionStage→execute_tier_zero_channel Rust per-step
  loop). **C.2 subplan locks:** the `host.*` arms + `host` namespace live in
  `execute_orchestrator` only because it's the sole Monty-driver fn with a
  FunctionCall match today; they are DORMANT and **MOVE to the C.6 driver fn**;
  C.2 does NOT touch execute_orchestrator. **C.7 deletes execute_orchestrator.**
- **Orchestrator script = `orchestrator:main` (class 10, protected, self-modifiable).**
  Compiled-in v0 = `DEFAULT_ORCHESTRATOR = include_str!("../../orchestrator/default.py")`
  (orchestrator.rs:71); `ORCHESTRATOR_TITLE = "orchestrator:main"` (:74). Loaded by
  `load_orchestrator_from_docs(&system_docs, allow_self_modify)` (:351) — reads
  shared memory docs for an `orchestrator:main` override, falls back to compiled-in
  v0 when self-modify off / no doc / store error. `ORCHESTRATOR_SELF_MODIFY=true`
  gates the DB override.
- **Current `default.py` (1637 lines) = OLD Model-A** — uses retired
  `__execute_action__`/`__execute_actions_parallel__`/`__assemble_prior_knowledge__`
  meta-primitives. Sibling: `segment_reduction.py`. **C.5 authors the NEW v3
  basic-mode script** (host.resolve_intent → compose_orchestrator → run_program →
  kohai_complete → post_reply → save-history). C.7 deletes default.py.

**C.5 forks to ask:** (A) where the new script lives + load mechanism (new
`basic_mode.py` compiled-in vs rewrite default.py in place vs seed as cl.10 DB
component); (B) does C.5 wire the `host.kohai_complete` Rust handler now or defer
to C.6; (C) how the script reaches Tier-1 prior-knowledge
(`assemble_prior_knowledge_with_hint` pub fn) + the no-match
`host-non-match-llm-answer` recipe — new host fn vs inside compose_orchestrator's
returned program vs dedicated arms; (D) C.5 verification strategy (unit test
driving execute_orchestrator with mock composition_port+LLM vs script+seed only,
verify in C.6).

## C.5 progress (2026-09-03/04)

- **Forks LOCKED:** A=new `orchestrator/basic_mode.py` compiled-in as the new
  `DEFAULT_ORCHESTRATOR` (default.py deleted in C.7); B=wire `host.kohai_complete`
  Rust handler in C.5; C=`compose_orchestrator`'s `ComposedProgram` embeds
  prior-knowledge via `tier` — no new host fns (script calls only resolve_intent,
  compose_orchestrator, run_program, kohai_complete, post_reply,
  resolve_component_by_name, check_signals); D=combine C.5 verification with C.6.
  Realization fork = FULL (build the complete interceptor ingress flow now).
- **Slice 1a DONE** — engine `KohaiPort` trait + `KohaiCallCtx`/`KohaiAnswer`/
  `KohaiUsage`/`KohaiPortError` in `executor/kohai_port.rs` (mirrors
  `CompositionPort`). **1b DONE** — `kohai_port: Option<Arc<dyn KohaiPort>>`
  wired into `ExecutionLoop` + `execute_orchestrator` + dispatch arm
  `"kohai_complete" if call.method_call` + `handle_kohai_complete` (parse
  `prompt` kwarg/positional, `.filter(is_object)` validate, None-port →
  `kohai_unavailable`, build `KohaiCallCtx` from thread, `port.complete(prompt,
  ctx, &**llm)` → `{ok,answer,usage}`) + 5 MockKohaiPort tests. **1c DONE** —
  `PgKohaiPort` FULL routing flow in composition `pg_kohai_port.rs` (parse prompt
  dict → `get_system_bundle` infallible prefix → build `CapturedPrompt` →
  `ForensicPacket::new`+save [AwaitingKohai] → `LlmBackend::complete(force_text)`
  → `with_kohai_response`+save [Complete] → `KohaiAnswer`; Sempai deferred).
  Trait sig `complete<'a>(&'a self,…,llm:'a dyn LlmBackend)->Future+'a` (unifies
  &self+llm — impl drives borrowed LLM inside future, unlike `compose`'s 'static).
  10 unit tests ungated; `#[cfg(feature="postgres")]` on DB struct. Both configs
  clippy-clean.
- **Slice 2 grounding (basic_mode.py authoring):** host-call return shapes —
  `run_program`→`{ok,return_value,stdout,error}`; `resolve_intent`→`{status:
  match|disambiguation|no_match|error,…}` (match:+component_id/step_link/
  component_name/class_code; disambiguation:+candidates[{component_id,
  class_code,score,class_label}] NO step_link; no_match: status only);
  `compose_orchestrator(component_id,step_link,user_input)`→`{ok,program:
  {steplist[{step_id,instructions,executable_code,tool_bindings}],skills
  [{id,class_code,name,body}],rust_directives,variables,assembled_program,tier},
  error}` — REQUIRES non-empty step_link matching a variant (NoVariantMatch on
  miss); `kohai_complete(prompt=)`→`{ok,answer,usage:{input,output,cost}}`;
  `post_reply(text=)`→None; `resolve_component_by_name(name,class_code)`→
  component dict|None; `check_signals()`→"stop"|{inject:content}|None. Bootstrap
  vars: `context` (list of `{role,content,…}`, role=Debug fmt "User"/"Assistant"/
  …), `goal`, `actions` (empty), `state`, `config`. FINAL contract:
  `parse_outcome` reads `result["outcome"]`+"response"; `sync_runtime_state`
  reads `result["state"]` → `FINAL({outcome:"completed",response,state})`.
  **GAP:** seeded host-save-history + host-non-match-llm-answer recipes have
  `variants:None` → compose returns NoVariantMatch → basic_mode.py degrades
  gracefully (non-match → ultimate fallback direct `host.kohai_complete`; save-
  history → best-effort skip). Seed default-variant fix deferred (C.2 refinement).
- **Slice 3 coupling:** swapping `DEFAULT_ORCHESTRATOR`→basic_mode.py breaks the
  default.py-helper-slicing tests (`eval_python_bool`/`eval_python_int`/
  `eval_python_object` slice at `"\ndef run_loop("` + run the helpers prefix).
  Resolution: update the 2 surviving slicing find markers → `"\ndef main("`
  (basic_mode.py starts with comment header + `def main` so helpers-prefix =
  comments, harmless to standalone snippets), DELETE obsolete helper-dependent
  tests (`select_skills_matches_curly_apostrophe_input` + the entire "Segment
  reduction helpers (Phase 3)" block — they test retired Model-A helpers
  `select_skills`/`_reduce_prompt`), update `load_orchestrator_*` asserts
  (`run_loop`→`def main`, `__llm_complete__`→`host.resolve_intent`). Standalone
  snippet tests (action_errors_*, regex_match reachability) SURVIVE (no helper
  deps). This is C.7's test-deletion pulled forward by the swap — final-version
  state.

### C.5 COMPLETE (2026-09-04, shipped `26b0b153`)
Deleted the 5 orphaned test constants (TEST_LARGE_CONTENT_SIZE/TEST_TRUNCATE_MAX
_OUTPUT/TEST_CONTENT_8K/TEST_CONTENT_4K/TEST_ESTIMATED_TOKENS) that the
segment-reduction deletion orphaned. Both engine configs + both composition
configs clippy-clean; engine tests green (96 orchestrator-module + 5
compose_orchestrator + 564 lib). basic_mode.py is now the compiled-in
`DEFAULT_ORCHESTRATOR`; the Model-A test scaffolding is gone (C.7's test-deletion
pulled forward). **C.5 done. Next: C.6 — production driver switch.** The driver
moves the dormant `host.*` arms + `host` namespace out of `execute_orchestrator`
into a cross-turn-persistent Monty session (D-C1) that runs basic_mode.py as the
turn driver, replacing the `canonical.rs` stage pipeline; end-to-end verify the
script drives a turn. Then C.7 retires `execute_orchestrator`/`default.py` +
updates the stale doc-comments at orchestrator.rs :1946/:2011/:2220/:2240/:2298/
:3154.

### C.6 grounding + forks LOCKED (2026-09-04)
C.6 = production driver switch. Current driver: `TurnRunnerWorker`
(turn_runner.rs:218) → `try_claim_and_run` → `driver_registry` →
`DefaultExecutorPipeline::execute` (canonical.rs:20 stage pipeline). C.6
replaces it with a cross-turn-persistent Monty session running basic_mode.py.
**C6-2 feasibility CONFIRMED:** `MontyRun::start` consumes self →
`RunProgress<T>`; `RunProgress::FunctionCall(call).resume(value, print)` resumes
with a FRESH print writer per call; the suspended `call` is owned/`'static`
(parameterized only by tracker T) and `Send` (execute_orchestrator already holds
it across `.await`). So a live VM handle CAN be parked across turns in a
conversation-keyed registry and resumed next turn. Mechanism: a new
`host.await_next_turn()` arm yields the suspended `call` back to the caller
(park) instead of resolving+resuming. Forks LOCKED: C6-1=B (direct
TurnRunnerWorker path, bypass driver_registry), C6-2=B (TRUE VM persistence —
rework basic_mode.py into a resumable long-running loop + park/resume primitive
+ session registry; heaviest, chosen deliberately), C6-3=B (delete canonical.rs
stage pipeline outright in C.6; stage logic already in host.* arms),
C6-4=C (CI/Docker e2e only, skip local). Nested subplan:
`subplan_problem_stepC6_production_driver_switch_of_saved_plan_to_v3.md`
(6 slices: 1=engine MontySession+park primitive, 2=rework basic_mode.py, 3=
session registry, 4=TurnRunnerWorker direct path, 5=retire canonical.rs, 6=
clippy+tests+mark done).

### C.5 SHIPPED COMPLETE + C.6 slice 1 design recorded (2026-09-04)
C.5 DONE: new `orchestrator/basic_mode.py` (172 lines, v3 basic-mode) +
DEFAULT_ORCHESTRATOR swap (default.py→basic_mode.py) + Model-A test retirement
(deleted select_skills/_parse_orchestrator_channel_steps/H.2 harness/segment-
reduction block/5 orphaned constants; −602 lines via the test mod deletions in
C.1 + the slice-3 sed). Both configs clippy clean; 564 lib + 96 orchestrator-
module + 5 compose_orchestrator tests green. Shipped `26b0b153` (code) +
`8b890159` (docs COMPLETE). Graceful degradation: seeded host-save-history +
host-non-match-llm-answer recipes carry variants:None → compose_orchestrator
NoVariantMatch → basic_mode.py falls back to direct host.kohai_complete; the
seed default-variant fix is DEFERRED to a C.2 refinement.
**C.6 slice 1 realization (DESIGN only, no code yet):** split slice 1 into a
single self-contained refactor that keeps `loop_engine.rs` UNTOUCHED. Add
`OrchestratorYield{Complete(OrchestratorResult),AwaitNextTurn}` +
`OrchestratorDeps<'a>` + `MontySession{progress,parked_call,total_tokens,
final_result,stdout}` + `MontySession::new` (extract setup :541-602) +
`MontySession::drive_to_yield` (extract loop :604-957 + a private
`DispatchOutcome{Resume,AwaitNextTurn}` so `host.await_next_turn()` parks the
suspended `call` into `self.parked_call` instead of dropping it = TRUE
persistence; resume it next drive with `new_input`). Refactor
`execute_orchestrator` to a thin delegation with its SIGNATURE UNCHANGED (maps
`AwaitNextTurn→Err(Orchestrator(classify_orchestrator_failure(...)))` non-
persistent). Unit test: park→resume→complete via `MontySession` directly.
Spec recorded in the C.6 subplan; shipped `9a033734`.

### C.6 slice 1 SHIPPED + slice 2 grounded (2026-09-04)
**Slice 1 SHIPPED `d26d08b7`:** the engine-side `MontySession` park/resume
primitive. Deviation from the design: **dropped `OrchestratorDeps<'a>`** —
instead gave `drive_to_yield` the SAME param list as `execute_orchestrator`
(minus `code`/`persisted_state`/`max_duration_override`, plus `new_input:
Option<MontyObject>`), so the ~25 host-call arm bodies stayed **byte-identical**
except 2 `self.` subs (`final_result`/`total_tokens`).
`OrchestratorYield{Complete(Box<OrchestratorResult>),AwaitNextTurn}` (boxed for
`large_enum_variant`). `MontySession{progress,parked_call:Option<FunctionCall<
LimitedTracker>>,total_tokens,final_result,stdout}`; `new` extracts setup;
`drive_to_yield` on entry resumes a parked `await_next_turn` with `new_input`,
then loops the dispatch; the `host.await_next_turn()` arm stores
`self.parked_call=Some(call)` + returns `Ok(AwaitNextTurn)` (call RETAINED =
true cross-turn persistence). `execute_orchestrator` = thin delegation,
SIGNATURE UNCHANGED → `loop_engine.rs` untouched; maps `AwaitNextTurn→Err`
non-persistent. 2 unit tests + 2 helpers reuse existing mocks. Gates green:
engine clippy clean (default+skills-db), 566/577 lib tests, 95 orchestrator-
module tests both configs. Diff scoped to orchestrator.rs (485+/182−).
**Slice 2 grounded:** rework `basic_mode.py` into a resumable long-running
loop — seed in-VM `history` from bootstrap `context` once (drop last User msg =
current turn's input, delivered via `host.await_next_turn()`); `while True:`
check_signals→stop→FINAL(stopped); `user_input=host.await_next_turn()` (park
point; turn-1 input arrives via the prime-then-resume: worker drives
`drive_to_yield(None)`→parks at first await_next_turn, then
`drive_to_yield(Some(turn1_input))`); resolve_intent→compose_orchestrator+
run_steplist (or non_match_answer); post_reply+save_history; append
User/Assistant to in-VM history; loop. Helpers (`def _...` above `def main`)
UNCHANGED → `eval_python_bool/int` prefix-extraction still works. No test
drives basic_mode.py e2e today → add a `MontySession::new(DEFAULT_ORCHESTRATOR)
+drive_to_yield(None)` park test (verifies `while True`+`host.*` parses in
Monty 0.0.16 + parks at first await_next_turn). Bootstrap contract
(context/goal/actions/state/config) unchanged → `build_orchestrator_inputs`
untouched. Skills: `program.skills` carried as an array while iterating the
steplist (consultation narrative for the Orchestrator; per-step
`executable_code` already concrete).

### C.6 slice 2 SHIPPED + slice 3 grounded (2026-09-04)
**Slice 2 SHIPPED `f5e3e59b`:** `basic_mode.py` reworked into a `while True`
resumable loop. Seed in-VM `history` from bootstrap `context` once (drop last
User msg = current turn's input, delivered via `host.await_next_turn()` so
per-turn append stays uniform). Per iteration: `host.check_signals()`→stop→
`FINAL(stopped)`; `user_input=host.await_next_turn()` (park point; empty→
`FINAL(completed,"")`); append User; `host.resolve_intent`→`_compose_and_run`
or `_non_match_answer(history,...)`; `host.post_reply`; `_save_history`; append
Assistant; loop. New `_seed_history` helper; all other helpers UNCHANGED →
`eval_python_bool/int` prefix-extraction (`find("\ndef main(")`) still works.
Entry point = `main(context,goal,actions,state,config)` (no `result=`/trailing
FINAL; main parks forever on the happy path). Bootstrap contract unchanged →
`build_orchestrator_inputs` untouched. New test
`default_orchestrator_parses_and_parks_at_first_await_next_turn` drives the real
`DEFAULT_ORCHESTRATOR` via `MontySession::new`+`drive_to_yield(None)` and asserts
`AwaitNextTurn` (verifies `while True`+`host.check_signals`+`host.await_next_turn`
parse in Monty 0.0.16 + first drive parks). **Discovery:** `execute_orchestrator`
is NOT test-dormant — `runtime::conversation::tests::{handle_message_spawns_
thread, handle_message_resumes_suspended_thread}` drive it via `ThreadManager`
→`ExecutionLoop::run`; the loop rework broke their `ThreadOutcome::Completed`
assertion (park→`AwaitNextTurn→Err`). Deleted both as Model-A (in
`brassclaw_engine::runtime`, C.7 deletion scope; `join_thread` is a `ThreadManager`
method that dies in C.7; spawn/resume re-covered at slice 4). Gates: engine
clippy clean (default+skills-db), 565/576 lib tests, 99 orchestrator-module
tests both configs.
**Slice 3 grounded:** conversation-keyed `MontySession` registry — a store keyed
by thread/conversation id holding parked `MontySession` handles (the VM state:
progress/parked_call/total_tokens/final_result/stdout; NO borrowed host deps —
those are re-supplied each `drive_to_yield`), with liveness/eviction (drop on
thread complete or TTL). `MontySession` is `pub`+owned+`Send` (holds
`RunProgress<LimitedTracker>`, already `Send` since `execute_orchestrator` held
it across `.await`). Lives downstream of engine (composition or brassclaw_reborn,
near `TurnRunnerWorker`); guarded by a `tokio::sync::Mutex` since
`drive_to_yield` is `async fn(&mut self)`. Slice 3 = registry type + get/insert/
remove/evict + unit tests; slice 4 = `TurnRunnerWorker` direct path uses it
(bypass `driver_registry`, retrieve-or-create per conversation, `drive_to_yield`
with the new input, apply the yield: Complete→turn done; AwaitNextTurn→park +
turn done).

**C.6 slice 3 SHIPPED (+ layering fork LOCKED A, `MontySession` Send/!Sync
finding):** Resolved the slice-3/4 layering fork. `MontySession::drive_to_yield`
needs 14 raw engine deps (`&Arc<dyn LlmBackend>`, `&Arc<dyn EffectExecutor>`,
`&Arc<LeaseManager>`, `&Arc<PolicyEngine>`, `&mut SignalReceiver`,
`Option<&broadcast::Sender<ThreadEvent>>`, `Option<&RetrievalEngine>`,
`Option<&Arc<dyn Store>>`, `Option<&PlatformInfo>`, `&Arc<dyn GateController>`,
`Option<&Arc<dyn RetrievalSource>>`, `Option<&Arc<dyn DynamicToolPort>>`,
`Option<&Arc<dyn CompositionPort>>`, `Option<&Arc<dyn KohaiPort>>`, `&mut
Thread`, `Option<MontyObject>`; `pg_pool` is `#[cfg(skills-db)]`). The worker
(`brassclaw_reborn`) only gets `Box<dyn AgentLoopDriverHost>` (a turns-layer port
trait exposing NONE of those) from `HostFactory::create_host`, and reborn must
not depend on engine. So the worker CANNOT call `drive_to_yield` itself.
**Fork C6-S3 = A (user):** new `MontyTurnDriverPort` trait in `brassclaw_turns`
(one `drive_turn` behavior method); composition impls it and OWNS the
`MontySessionRegistry`; `TurnRunnerWorker` holds `Arc<dyn MontyTurnDriverPort>`
and calls it for Monty turns → bypasses `driver_registry` (C6-1=B kept). No
reborn→engine coupling; `MontySession` hidden in composition. (B rejected:
engine-dep-on-reborn + 14-dep data-bag seam + yield→exit mapping pulled into
reborn → blurs Loop boundary into Products.)
**Registry = `crates/brassclaw_reborn_composition/src/session_registry.rs`**
(`pub(crate) mod` in lib.rs). Generic core `SessionRegistry<K,V>` =
`tokio::sync::Mutex<HashMap<K, Entry<V>>>`, `Entry<V>{value, last_used:
Instant}`; bounds `K: Hash+Eq+Clone+Send+'static`, `V: Send+'static`. Methods:
`checkout_or_create(key, init)` (remove+return if present; else release lock +
run init — drives happen OUTSIDE the lock; same-key concurrency prevented by the
turn lease), `park(key,value)` (insert+stamp idle; overwrites stale),
`drop_session(key)->Option<V>` (on Complete), `evict_expired(ttl)->usize`
(`retain` idle≤ttl), `len`/`is_empty`/`contains`. Alias
`type MontySessionRegistry = SessionRegistry<TurnScope, MontySession>`.
**KEY finding: `MontySession: !Sync` but `Send`** (Monty `Heap` in
`RunProgress<LimitedTracker>` is `!Sync`). Registry only needs `V: Send`;
`tokio::sync::Mutex` → `MontySessionRegistry: Send+Sync` (shareable via `Arc`).
Compile-time test asserts `MontySession: Send` + `MontySessionRegistry:
Send+Sync`. Transient `#![allow(dead_code)]` until slice 4 wires it. Gates:
composition clippy clean (default+skills-db, `-D warnings`), composition `--lib`
704 passed (697+7 new: checkout-create, park→checkout-no-init, drop_session,
evict-drops, evict-keeps-fresh, park-overwrites, Send/Sync-alias).
**Next: slice 4 = `MontyTurnDriverPort` trait (turns) + composition impl owning
`Arc<MontySessionRegistry>` (build the 14-dep arg list, `checkout_or_create`→
`drive_to_yield`→`park`/`drop_session`, map `OrchestratorYield`→`LoopExit`) +
`TurnRunnerWorker` direct path (bypass `driver_registry`).**

### C.6 slice 4 grounding — redirect to orchestrator-centric (portion 140)

**Redirect (user):** stopped spelunking `canonical.rs`/`PlannedDriver`/
`brassclaw_agent_loop::executor` (`exit_helpers`/`capabilities`/`pipeline`) —
that is the OLD Model-A stage machinery C.6-slice-5/C.7 retire. **Concentrate on
the orchestrator.**

**Key grounding facts (orchestrator side, already known):**
- Production turn driver today = `TurnRunnerWorker`→`driver_registry`→
  `PlannedDriver` (reborn)→`CanonicalAgentLoopExecutor` (canonical.rs stages).
  `execute_orchestrator`/`ExecutionLoop`/`ThreadManager` (brassclaw_engine) are
  DORMANT Model-A (C.7 deletion). There is NO `impl AgentLoopDriver for
  ExecutionLoop`.
- New arch: the orchestrator (`basic_mode.py` via `MontySession::drive_to_yield`)
  IS the loop — it performs every side effect itself via `host.*`
  (`post_reply`/`save_history`/`check_signals`/`compose_orchestrator`/
  `run_program`/`kohai_complete`). The driver does NOT replicate canonical's
  host-port `LoopCompleted` assembly (`reply_message_refs`/`result_refs`/
  `final_checkpoint_id`/`usage_summary_ref` built in
  `executor/exit_helpers.rs`+`capabilities.rs`).
- `OrchestratorYield = Complete(Box<OrchestratorResult{outcome,tokens_used,
  tier_zero_outcome}>) | AwaitNextTurn`. `LoopExit = Completed/Blocked/
  Cancelled/Failed`.

**Simplified slice-4 shape (orchestrator-centric):**
`PersistentMontyDriver` (composition, impl `AgentLoopDriver` or the turns
`MontyTurnDriverPort`) holds `Arc<MontySessionRegistry>` + the 14 engine-dep
`Arc`s + pg_pool. `run`/`resume`: `checkout_or_create(turn_scope)`→
`drive_to_yield(...14 deps..., new_input)`→ match yield: `Complete`→
`drop_session` + **minimal** `LoopExit::Completed` (orchestrator already posted
reply/saved history); `AwaitNextTurn`→ `park` + `LoopExit::Completed` (turn done,
VM parked for next user input). Worker holds `Arc<dyn MontyTurnDriverPort>`,
calls it directly for Monty turns (bypass `driver_registry`, C6-1=B kept).
**Open: how minimal can the `LoopExit` be (does the worker need
`reply_message_refs`/`final_checkpoint_id` populated, or can the orchestrator's
own `host.*` side effects suffice)? + Monty-turn detection in worker.**

### C.6 slice 4a — prepare_monty_session helper (portion 140)

**Forks locked (slice 4):** F4-2=B (factor engine bootstrap helper), F4-4=B
(always Monty — worker bypasses driver_registry every turn; matches C6-3=B
delete canonical outright). F4-1 forced (driver owns 14 engine-dep Arcs —
turns-layer host exposes none; reborn can't dep on engine). F4-3 de-risked
(minimal `LoopExit::Completed` w/ empty refs — `loop_exit_applier.rs:232`
treats empty refs as trusted; orchestrator already persisted reply via
`host.post_reply`/`host.save_history`).

**F4-2b (bootstrap scope) resolved by reading, not asking:**
`build_orchestrator_inputs` passes thread messages as `context` + persisted_state
as `state`; `basic_mode.py` seeds in-VM `history` from `context` (dropping last
User) and assembles ALL prompts itself via `host.*` — it does NOT rely on the
Model-A codeact system prompt in `thread.messages`. So the new path needs only a
MINIMAL bootstrap: load `Thread` + load orchestrator code + persisted_state (from
`thread.metadata.runtime_checkpoint`) + `MontySession::new`. Skip Model-A
`refresh_system_prompt`/`persist_runtime_state`/`store_runtime_checkpoint`
(orchestrator persists via `host.save_history`; runner/applier handles turn
state). `load_orchestrator_from_docs(docs, allow_self_modify)` returns
`DEFAULT_ORCHESTRATOR` (= basic_mode.py) when self-modify off (default) — docs
unused. `RUNTIME_CHECKPOINT_METADATA_KEY` is `pub const` in
`runtime::manager`; `self_modify_enabled()` reachable as
`crate::runtime::self_modify_enabled()`; `Thread::transition_to` pub.

**Shipped (4a):** `prepare_monty_session(thread, store, max_dur) ->
Result<MontySession, EngineError>` in `orchestrator.rs:1071` — the FRESH-SESSION
half of the bootstrap (fetch system_docs → load_orchestrator_from_docs → extract
persisted_state → `MontySession::new`). The composition `PersistentMontyDriver`
(4c) will call it inside `MontySessionRegistry::checkout_or_create`'s init
closure so a session is built only when no parked session exists; the per-turn
half (load Thread via `store.load_thread(thread_id)` + transition to Running)
lives in the composition driver. +2 unit tests
(`prepare_monty_session_constructs_from_fresh_thread`,
`prepare_monty_session_loads_real_orchestrator_and_parks`). Gates: engine clippy
clean (default + skills-db, `-D warnings`), engine `--lib` 567 passed (565+2).
**Next: 4b = `MontyTurnDriverPort` trait in turns; 4c = composition impl; 4d =
worker always-Monty direct path.**

### C.6 slice 4b + 4c-prep (portion 140)

**4b SHIPPED `c3ff7722`:** `MontyTurnDriverPort` trait in
`brassclaw_turns::run_profile::driver` (re-exported at turns root). One
`drive_turn(AgentLoopDriverRunRequest, &AgentLoopDriverHost) -> Result<LoopExit,
AgentLoopDriverError>` method — NO run/resume split (the registry IS the resume;
every turn is a uniform drive_turn). Reuses the AgentLoopDriver request/host/exit
types so the worker applies the exit via the existing `LoopExitApplier`. The
worker will hold `Arc<dyn MontyTurnDriverPort>` and call it directly for every
turn (F4-4=B always-Monty, bypass driver_registry). Gates: turns clippy clean.

**4c grounding — key findings:**
- `AgentLoopDriverRunRequest` = `{turn_id, run_id, resolved_run_profile}` only
  (NO scope, NO input). The driver gets `scope`+`thread_id` from
  `host.run_context()` (`LoopRunContext` at host.rs:534). Turn input (the new
  User message) is NOT in the run request — the driver extracts it from the
  loaded `Thread` (last User message; basic_mode.py drops the last User from
  seeded history and re-delivers it via `host.await_next_turn()`).
- The Monty driver does NOT need `AgentLoopDriverHost` ports for the
  orchestrator's `host.*` work — those dispatch engine-internally via the 14
  deps (composition_port, kohai_port, store, etc.) inside `drive_to_yield`. The
  host is only needed for `run_context()` (scope/thread_id) + the worker's
  model-route snapshot flow.
- `store.load_thread(thread_id)` loads the Thread (manager.rs:324). Registry
  holds `MontySession` (VM) only; Thread re-loaded each turn.

**4c-prep SHIPPED (registry):** replaced `checkout_or_create` (sync init) with
`try_checkout(&key) -> Option<V>` (non-creating). Reason: `prepare_monty_session`
is async (fetches system_docs) and must NOT run under the registry lock; the turn
lease makes the `try_checkout`-then-`prepare_monty_session` window safe; and on
turn N a parked session returns via `try_checkout` WITHOUT wasteful code/doc
loading (prepare runs only on turn 1). Updated 3 tests. Gates: composition clippy
clean (default + skills-db), 7 registry tests pass.
**Next: 4c = `PersistentMontyDriver` impl (owns `Arc<MontySessionRegistry>` + the
14 engine-dep `Arc`s + pg_pool; `drive_turn`: load_thread → transition → extract
last User input → `try_checkout`/`prepare_monty_session` → `drive_to_yield` →
map `OrchestratorYield`→minimal `LoopExit` → `park`/`drop_session`).**

**Recipe-system conversion investigation (pre-4c, per user redirect):**
Mapped every `drive_to_yield` dep to its dispatch arms + the Step 27.0 LOCKED
disposition. Result:
- **3 deps are dead-walking** (only used by arms C.7 retires): `retrieval`
  (RetrievalEngine, `__retrieve_docs__` DROPPED), `platform_info`
  (`__llm_complete__` RETIRED), `_retrieval_source` (already unused, param
  underscored). They drop with C.7 — NOT a recipe conversion, just deletion.
  15 deps → 12 in the final version.
- **10 deps are genuine runtime services** (the Executioner's muscle, not
  recipe-convertible): `llm`, `effects`, `leases`, `policy`, `gate_controller`
  (all consumed by `host.run_program`'s nested execute_code), `signal_rx`
  (`check_signals`), `event_tx` (`post_reply`+`run_program`), `store`
  (`validate_component` WRITE + `skill_list` + bootstrap `list_shared_memory_docs`
  — writes/system-docs the composition_port doesn't own), `kohai_port`
  (`kohai_complete` LLM handoff — the service; the recipe only decides tier),
  `dynamic_tools` (the `host.<tool>` fallthrough dispatch — the runtime half of
  `rust_directives`; the LOADING already planned to fold into compose_orchestrator
  in C.6, but the dispatch port STAYS → no Arc-count reduction).
- **THE ONE genuine recipe-system consolidation**: `pg_pool` + `composition_port`
  → a unified `ComponentPort`. The IBS (PgCompositionPort) ALREADY owns a pool +
  component resolution (`fetch_components_by_ids`/`lookup_component_class`); and
  `resolve_intent`/`fetch_component`/`resolve_component_by_name`/`skill_list` are
  ALL component-store reads the IBS naturally owns. Unifying = 2 deps → 1 (12→11)
  + aligns with "IBS owns components."
- Net: recipe conversion is a SMALL win (1 dep). The bigger simplification is
  just completing C.7 (retire 3 dead deps + their arms: 15→12).
**Fork to user: (A) consolidate pg_pool+composition_port→ComponentPort as a
dedicated substep BEFORE assembling the driver (driver born 11-dep); (B) defer —
assemble driver with current 12 deps now, consolidation optional later; (C) skip
consolidation (bare pg_pool works; focus on driver + C.7 retirement).**

### Portion 142 — option-A ComponentPort consolidation EXECUTED (gate green)

User LOCKED **A**: consolidate `pg_pool`+`composition_port`→unified `ComponentPort`
BEFORE assembling the `PersistentMontyDriver`. Executed the full consolidation
this portion; all 4 gates green (engine + composition × default + skills-db),
tests green both configs. **NO commit yet at turn start** — committed below.

- **Trait (`composition_port.rs`):** renamed `CompositionPort`→`ComponentPort`,
  `CompositionPortError`→`ComponentPortError`. Kept `compose` (unchanged). Added
  4 trait methods (each `Pin<Box<dyn Future+Send+'_>>`): `resolve_intent(&ComponentScope,
  &str)→Result<IntentResolution,…>`; `fetch_component(&ComponentScope, Uuid,
  i32)→Result<Option<ComponentItem>,…>`; `resolve_component_by_name(&ComponentScope,
  &str, i32)→Result<Option<ComponentItem>,…>`; `list_skills(&Thread)→Result<Vec<Value>,
  …>`. **dyn-compat fix:** `resolve_component_by_name` originally took
  `impl AsRef<str>` → NOT dyn-compatible (generic method) → clippy E0038 on
  `Arc<dyn ComponentPort>`. Changed to `&str` (handler passes `&name`).
- **Handlers (`orchestrator.rs`):** `replace_all CompositionPort→ComponentPort` +
  `composition_port→component_port`; dropped the `#[cfg] pg_pool` param from
  `drive_to_yield` + `execute_orchestrator` (17→16 params, 15→14 deps); rewired
  all 7 dispatch arms (list_skills×2 drop store+pg_pool→component_port;
  fetch_component×2, resolve_component_by_name×2, resolve_intent → component_port);
  rewrote 4 handler bodies to thin-call the port (shed `#[cfg]` wrappers, degrade
  to null/no_match/empty when port `None`); extracted the MemoryDoc fallback out
  of `handle_list_skills` into `pub async fn list_skills_from_store(store, thread)
  →Vec<Value>` + rewrote `handle_list_skills` to a thin delegate
  (`port.list_skills(thread).await.unwrap_or_default()`).
- **Mock + tests:** `MockComponentPort` impls all 5 trait methods (4 new return
  `Unavailable`/empty). Dropped the `#[cfg] None` pg_pool arg from all 5
  `drive_to_yield` test call sites (via `replace_all`). Rewrote
  `handle_list_skills_returns_shared_skills_from_other_projects` →
  `list_skills_from_store_returns_shared_skills_from_other_projects` (drives the
  extracted free fn). Added 2 no-port degrade tests:
  `handle_list_skills_no_port_returns_empty_list` +
  `handle_resolve_intent_no_port_returns_no_match` (missing-arg + no-port).
  Fixed a `+ `steps`` doc line rustdoc parsed as a list marker (→ `and`).
- **Dormant path (`loop_engine.rs` + `runtime/manager.rs`):** renamed field
  `composition_port`→`component_port` + builder `with_composition_port`→
  `with_component_port` + `new()` init + the spawn-path/`execute_orchestrator`
  call site; **REMOVED** the `pg_pool` field + `with_pg_pool` builder + `new()`
  init + the `#[cfg] self.pg_pool.as_deref()` call arg + the spawn-path
  `#[cfg]{ if let Some(pool)=self.pg_pool.clone(){exec_loop.with_pg_pool(pool)} }`
  block. Doc comments updated (component_port now owns the pool the SEC-01 host
  fns read). Zero external callers of `with_pg_pool`/`with_composition_port`/
  `PgCompositionPort::new` (dead-until-wiring) → no blast radius outside engine.
- **Impl (`pg_composition_port.rs`):** `PgCompositionPort` gained
  `store: Option<Arc<dyn Store>>` (MemoryDoc fallback for `list_skills`);
  `new(pool)`→`new(pool, store)` (0 callers). Impl'd the 4 new `ComponentPort`
  methods (all inside `#[cfg(skills-db)]`): `resolve_intent` (ComponentScope→
  IntentScope field-copy → engine `resolve_intent(pool,&scope,&input)` →
  err `Failure`); `fetch_component` (`fetch_component_by_id`→first item→
  `Option<ComponentItem>`); `resolve_component_by_name` (`fetch_component_by_name`,
  same); `list_skills` (skills-db fast path `fetch_llm_skills_as_json`+
  `scope_from_thread_ids`; on `Err` fall back to `list_skills_from_store(&store,
  &thread)` if store present, else empty). All futures `'static` (clone call
  args; `Thread: Clone`). Imports: `intent_system::{IntentScope,IntentResolution,
  resolve_intent}`, `retrieval_source::{fetch_component_by_id,by_name}`,
  `executor::db_skill_loader::{fetch_llm_skills_as_json,scope_from_thread_ids}`,
  `executor::orchestrator::list_skills_from_store`, `traits::store::Store`,
  `types::thread::Thread` (all cfg-gated).
- **Doc drift (deferred):** `04-ibs.md` + `saved_plan_to_v3.md` still say
  `CompositionPort` (the old trait name). Code-only change this slice; docs sync
  is a follow-up (the trait is `pub` but only impl'd by composition → internal).
- **Gates:** `cargo clippy -p brassclaw_engine --all-targets [--features
  brassclaw_engine/skills-db] -- -D warnings` ✓✓; `cargo clippy -p
  brassclaw_reborn_composition --all-targets [--features skills-db] -- -D
  warnings` ✓✓; `cargo test -p brassclaw_engine [--features skills-db]` ✓✓;
  `cargo test -p brassclaw_reborn_composition [--features skills-db]` ✓✓. Disk
  23Gi free / 89% (no clean). Base HEAD `34fe82b6` (user advanced concurrently).

**Next: slice 4c = `PersistentMontyDriver` impl (owns `Arc<MontySessionRegistry>` +
the resolved 14 deps; `drive_turn`: load_thread→Running→extract last User input→
`try_checkout`/`prepare_monty_session`→`drive_to_yield`→map `OrchestratorYield`→
minimal `LoopExit::Completed` (empty refs)→park/drop_session). Then 4d =
`TurnRunnerWorker` always-Monty direct path + composition wiring; 4e = both-configs
gate + mark slice 4 done; 5 = retire `canonical.rs`; 6 = mark C.6 done → C.7
(retire `execute_orchestrator` + `default.py` + `ExecutionLoop`/`ThreadManager`/
`brassclaw_engine::runtime` + stale doc-comments) → mark C done → proceed to A.**

**Slice 4c — `PersistentMontyDriver` impl (composition).** File:
`crates/brassclaw_reborn_composition/src/persistent_monty_driver.rs` (new). Impl
`MontyTurnDriverPort` (turns `run_profile/driver.rs:116`, `#[async_trait]`).

- **`SignalBroker`** (user-locked A) = `Mutex<HashMap<TurnScope, SignalSender>>`
  + `set`/`remove`/`send`. `send` clones the tx out of the lock, drops the guard,
  THEN awaits `tx.send` — never holds the tokio Mutex across an await. Holds the
  per-conversation sender for the turn currently in flight so slice 4d's
  `TurnRunnerWorker` can forward `Stop`/`Suspend`/`InjectMessage` into
  `host.check_signals` mid-drive. Cleared when `drive_turn` returns.
- **`PersistentMontyDriver`** owns `Arc<MontySessionRegistry>` +
  `Arc<SignalBroker>` + `store: Arc<dyn Store>` (single field = thread loader AND
  shared-docs store, passed `Some(&self.store)` to both `load_thread`-equiv +
  `prepare_monty_session`/`drive_to_yield`) + the 8 live engine deps
  (`llm`/`effects`/`leases`/`policy`/`event_tx`/`gate_controller`/`dynamic_tools`/
  `component_port`/`kohai_port`) + `max_duration_secs`. The 3 dead-walking deps
  (retrieval / platform_info / _retrieval_source) are passed `None` to
  `drive_to_yield` (retire in C.7). All mutable state behind `Arc`/`Mutex` →
  `drive_turn` takes `&self`; driver is `Send + Sync` (asserted in test).
- **`drive_turn`** (trait): `host.run_context()` → clone `scope` →
  `load_thread(context)` (turns `ThreadId`→engine `ThreadId(pub Uuid)` via
  `Uuid::parse_str`; miss/error → `Failed`) → `last_user_input_string(&thread)` →
  fresh `signal_channel(32)` → `signal_broker.set(scope, tx)` →
  `drive_turn_inner` → `signal_broker.remove(scope)` → return.
- **`drive_turn_inner`**: `try_checkout(&scope)` → `Some(parked)` or
  `None`→`prepare_monty_session` + **prime** `drive_one(None)` (turn 1 needs two
  drives: prime parks at the first `host.await_next_turn()`; `Complete` on prime
  → return completed_exit early); then **resume** `drive_one(Some(user_input))` →
  `Complete`→`drop_session`, `AwaitNextTurn`→`park(scope.clone(), session)`; then
  `completed_exit(context)`.
- **`drive_one`** centralizes the 14-dep forwarding to
  `session.drive_to_yield(...)` with `new_input =
  user_input.map(|s| MontyObject::String(s.to_string()))`.
- **Completion handshake:** `completed_exit` → `LoopExit::Completed(
  LoopCompleted{NoReply, empty refs, exit_id =
  LoopExitId::new("exit:{run_id}-completed")})`. Orchestrator owns the durable
  reply via `host.post_reply`; trusted applier accepts empty-ref completed exits.
- **`last_user_input_string`** mirrors `build_orchestrator_inputs`'
  `bootstrap_messages` choice (`internal_messages` if non-empty else `messages`)
  so the input delivered via `host.await_next_turn()` is the same msg
  `_seed_history` dropped. `last_user_input_from_messages` = last `User` content.
- **monty dep:** added `monty = { git=..., tag="v0.0.16" }` to composition
  Cargo.toml (only `MontyObject::String` carrier needed; composition already
  deeply couples to engine). `pub(crate) mod persistent_monty_driver;` in lib.rs.
  Transient `#![allow(dead_code)]` until slice 4d wires the driver into the
  assembled runtime + worker direct path (then removed).
- **Tests (8, both configs):** SignalBroker set+send+recv delivers; remove drops
  sender → recv None (channel closed); send-no-entry noop (no panic/block);
  `last_user_input_from_messages` last-User / no-User-empty / empty-transcript;
  `completed_exit_id` builds `exit:{run_id}-completed`; `PersistentMontyDriver` +
  `SignalBroker` `Send + Sync` compile-time assert. Full `drive_turn` e2e is
  CI/Docker (C6-4=C).
- **Gates:** `cargo clippy -p brassclaw_reborn_composition --all-targets
  [--features skills-db] -- -D warnings` ✓✓; `cargo test -p
  brassclaw_reborn_composition [--features skills-db] --lib
  persistent_monty_driver` → 8 passed ✓✓. Disk 16Gi free / 92% → cleaned
  composition first (−9.3Gi). One clippy nit fixed (`&format!(...)`→`format!()`).

**Next: slice 4d = `TurnRunnerWorker` always-Monty direct path + composition wiring
(construct `PersistentMontyDriver::new(registry, signal_broker, store, llm,
effects, leases, policy, event_tx, gate_controller, dynamic_tools, component_port,
kohai_port, max_duration_secs)`; wire `Arc<SignalBroker>` into the worker for
in-turn signal forwarding; worker holds `Arc<dyn MontyTurnDriverPort>` + calls
`drive_turn` directly every turn, bypassing `driver_registry`). Then 4e = both-configs
gate + mark slice 4 done; 4f = retire `canonical.rs`; 5 = mark C.6 done → C.7
(retire `execute_orchestrator` + `default.py` + `ExecutionLoop`/`ThreadManager`/
`brassclaw_engine::runtime` + stale doc-comments) → mark C done → proceed to A.**
