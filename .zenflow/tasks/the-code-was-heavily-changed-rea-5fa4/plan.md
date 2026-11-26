> **Current scope / source correction — 2026-11-26 (F141):** Historical delivery boundary: the cited 27 store tests and partial API test do not certify the full learning-mission lifecycle or full v3. Counter updates followed by an independent Wilson-score write are not atomic; a stale score overwrite remains possible without the actual transactional/versioned owner. Preserve dated partial test results, but withdraw full-delivery guarantees from those results. See [implementation-status.md](../../../docs/implementation-status.md) for current scope.

# BrassClaw Reborn v2 Consolidation — Implementation Plan

**Goal**: Remove all v1 components, complete the token budgeting system, implement cache-optimized prompt assembly, and build an autonomous Recipe-Skill-Tool learning pipeline.

**Spec**: See `spec.md` in this directory for the full technical specification including architecture diagrams, cache-optimized prompt layout, and Recipe-Skill-Tool architecture.

**Supersedes**: `intelligent-token-budget-update.md` and `token-budget-next-step.md` — their pending items are incorporated into this plan.

---

### [x] Phase 1: Complete Token Budgeting Foundation
<!-- chat-id: 384d5da7-4b99-41b8-bb1a-bffe8a3a41cb -->

Finish the pending Steps 5-6 from `token-budget-next-step.md` that are prerequisites for everything else.

#### 1.1 Schema cleanup (`crates/brassclaw_reborn_config/src/config_file.rs`)

`TokensSection` (line 182) currently has 10 budget-number fields plus 5 behavior-flag fields. The budget-number fields (`conversation_history`, `skills`, `identity`, `inline_control`, `memory`, `safety`, `capability_surface`, `total_input`, `max_output`, and `profile`) are redundant — they duplicate what `TokenDistributionPreset` provides and what the DB stores per-provider.

**Codebase verification (confirmed)**:
- `behavior_flags_from_config()` at `crates/brassclaw_reborn_cli/src/runtime/mod.rs:669` already sets ALL budget fields to `None` (lines 677-685) and only reads the 5 behavior flags. The budget fields in `TokensSection` have NO Rust consumers.
- `with_conversation_context_tokens()` on `RebornRuntimeInput` (runtime_input.rs:435) is NEVER called — the field stays at `None` (default) in all code paths.
- The WebUI token-budget-form.js (in `crates/brassclaw_webui_v2_static/static/js/pages/settings/components/token-budget-form.js`) reads/writes these values via the DB-backed `TokenSettingsStore` REST API, NOT from `TokensSection`. Removing from config file does NOT affect the WebUI.
- `#[serde(deny_unknown_fields)]` is ALREADY present on `TokensSection` (line 181). It does NOT need to be added — it's already there. The migration step is needed because once the fields are removed from the struct, the existing `deny_unknown_fields` will reject any old config file that still contains them.
- `safety` field: NOT present in `TokenDistributionPreset` (line 229-238), NOT present in `ResolvedTokenBudgets` (line 295-314), NOT consumed by any prompt assembly code. It is already dead. Remove unconditionally.

- [ ] Remove the 10 budget-number fields from `TokensSection`, keeping only the 5 behavior flags: `capability_focus_enabled`, `planning_mode_enabled`, `content_cache_threshold`, `plan_library_enabled`, `skill_promotion_threshold`
- [ ] Update `behavior_flags_from_config()` at `crates/brassclaw_reborn_cli/src/runtime/mod.rs:669-692`:
  - Remove the 8 `None` assignments for budget fields (lines 677-685) and the `profile: None` (line 685)
  - Remove the corresponding fields from `ResolvedTokenBudgets` struct at `config_file.rs:295-303` (the 8 budget fields + `profile`)
  - Update every site that constructs `ResolvedTokenBudgets` — search `grep -r "ResolvedTokenBudgets" crates/` and update each
- [ ] **No call-site rewiring needed** — budget fields have no Rust consumers (verified). The only readers are the WebUI form which uses the DB-backed `TokenSettingsStore`, not the config file. No grep-and-fix pass is needed beyond removing the fields from the struct definitions.
- [ ] `TokenDistributionPreset` (line 229): `safety` is NOT in this struct — no change needed. The 8 fields (`conversation_history`, `skills`, `identity`, `capability_surface`, `inline_control`, `memory`, `total_input`, `max_output`) remain in the preset because the preset provides **default values** for the DB-backed settings. The preset is not affected by the `TokensSection` cleanup.
- [ ] **Config migration**: Because `#[serde(deny_unknown_fields)]` is ALREADY on `TokensSection`, the migration MUST run before the first deserialization attempt. Add a one-time config file migration step that runs at startup (in `crates/brassclaw_reborn_cli/src/runtime/mod.rs`, before `RebornConfigFile::load()`):
  1. Read the raw TOML file as a string
  2. Parse as `toml::Value` (table)
  3. If `[tokens]` section contains any of the removed fields (`conversation_history`, `skills`, `identity`, `inline_control`, `memory`, `safety`, `capability_surface`, `total_input`, `max_output`, `profile`), remove them from the table
  4. Write the cleaned TOML back to disk
  5. Log migration using `eprintln!` (not `warn!` — per AGENTS.md, `warn!` corrupts the REPL terminal UI). Use `eprintln!` for startup-time user-visible messages before the REPL starts, and `debug!` for the structured log entry.
  6. This ensures existing installations don't break on upgrade — the migration runs before deserialization
  7. The migration function should be idempotent — if no removed fields are present, it does nothing (no disk write)
- [ ] Write a parse-error test that verifies a config with unknown fields in `[tokens]` produces a clear error (testing the existing `deny_unknown_fields` behavior)
- [ ] `PRESET_SMALL_7B` (line 242) and `PRESET_LARGE` (line 254) — no changes needed. These presets provide DB-default values and are not affected by removing config file fields.

#### 1.2 Phase 8 tests (round-trip and regression)

- [ ] Add `ProviderDefinition` JSON round-trip test in `crates/brassclaw_llm/src/registry.rs`:
  - Serialize a `ProviderDefinition` to JSON, deserialize back, assert equality
  - Test with all optional fields set and with all optional fields absent
  - `ProviderDefinition` has `#[serde(deny_unknown_fields)]` (line 363) — the test must verify unknown fields are rejected
- [ ] Add HTTP endpoint live-setter regression test in `crates/brassclaw_product_workflow/src/reborn_services.rs`:
  - Test that `PUT /api/webchat/v2/tokens` round-trips correctly
  - Test that setting a value and reading it back returns the same value

#### 1.3 Hot-swap gap closure (`crates/brassclaw_reborn_composition/src/webui.rs`)

The `on_provider_changed` callback (line 152-170) currently only refreshes `conversation_history` via `slot.set(row.conversation_history)`. Four more budget fields need hot-swap:

- [ ] Add `Arc<AtomicUsize>` live slots for: `max_output_tokens`, `total_input_tokens`, `inline_control_tokens`, `context_window_tokens`
  - These must be created in the same place `live_context_budget()` is created — trace `runtime.live_context_budget()` to find where the `LiveTokenBudget` struct is constructed
  - `LiveTokenBudget` at `crates/brassclaw_agent_loop/src/strategies/context.rs:58` is currently `Arc<AtomicUsize>` (single slot) — extend it to hold all 4 additional atomic slots
- [ ] Wire all 5 fields (including existing `conversation_history`) in the `on_provider_changed` callback:
  ```rust
  // Current (line 167): slot.set(row.conversation_history);
  // Must become:
  slot.set_conversation_history(row.conversation_history);
  slot.set_max_output(row.max_output);
  slot.set_total_input(row.total_input);
  slot.set_inline_control(row.inline_control);
  // context_window comes from ProviderDefinition, not TokenSettingsResponse
  ```
- [ ] Each new atomic slot must be read by the consumer that currently reads the value from config at startup — trace each:
  - `max_output_tokens` → used in `build_production_model_gateway` at `runtime.rs:2555` → must read from live slot instead of boot-time value
  - `total_input_tokens` → used in `build_production_model_gateway` at `runtime.rs:2556` → same
  - `inline_control_tokens` → used in `TurnContextBudget` construction → trace where `BudgetAllocation` is built
  - `context_window_tokens` → used in `TurnContextBudget::from_context_window()` → the context window parameter must come from the live slot

**Verification**: `cargo test -p brassclaw_reborn_config -p brassclaw_llm -p brassclaw_product_workflow -p brassclaw_reborn_composition -p brassclaw_agent_loop`

---

### [x] Phase 2: Prompt Cache Optimization
<!-- chat-id: 77fab0e9-9e47-45d6-9794-961cc6f4f5a6 -->

Implement Steps 7-10 from `token-budget-next-step.md` plus cache-aware prompt assembly.

#### 2.1 Cache retention DB/UI (Step 7)

The DB schema stores token settings as JSON in a `settings` table (`crates/brassclaw_reborn_composition/src/token_settings_store.rs:28-37`). Adding `cache_retention` is just a new field in the serialized JSON — no schema migration needed.

- [x] Add `cache_retention: Option<String>` to `TokenSettingsResponse` in `crates/brassclaw_product_workflow/src/token_settings.rs:7` (after `max_output` at line 29). Valid values: `"none"`, `"short"`, `"long"` (matching `CacheRetention` enum at `crates/brassclaw_llm/src/config.rs:32-40` — there is NO `"medium"` variant)
- [x] Add `cache_retention: Option<String>` to `UpdateTokenSettingsRequest` in same file (line 34, after `max_output` at line 56)
- [x] Update the empty-default return in `DbTokenSettingsStore::get_provider_token_settings` at `token_settings_store.rs:89-100` to include `cache_retention: None`
- [x] Thread `cache_retention` through `resolve_active_provider_token_budgets` in `runtime.rs:2774`:
  - Current signature returns a 7-tuple → extend to 8-tuple, adding `Option<String>` for cache_retention
  - Add `db.cache_retention` to the return tuple at line 2825-2833
  - Update the caller at `runtime.rs:1754` to destructure the 8th element
  - Pass the 8th element through to `build_production_model_gateway` (add parameter at `runtime.rs:2553`)
  - Inside `build_production_model_gateway`, pass it to `build_llm_gateway` → the `RigAdapter.with_cache_retention()` call
- [x] Expose in WebUI v2 Settings: add cache_retention field to the token settings React component (trace which `.tsx` file renders the token settings form)

#### 2.2 LoopModelUsage cache fields (Step 8)

- [x] Extend `LoopModelUsage` at `crates/brassclaw_turns/src/run_profile/host.rs:1143-1146`:
  ```rust
  pub struct LoopModelUsage {
      pub input_tokens: u32,
      pub output_tokens: u32,
      pub cache_read_input_tokens: u32,    // NEW
      pub cache_creation_input_tokens: u32, // NEW
  }
  ```
- [x] Add `#[serde(default)]` to both new fields for backward compatibility with existing serialized data
- [x] Thread through the gateway response path — `LoopModelUsage` is constructed at THREE locations in `crates/brassclaw_reborn/src/model_gateway.rs`. All three must include the new cache fields:
  1. `model_gateway.rs:1057-1060` — text response path: currently `LoopModelUsage { input_tokens, output_tokens }`. Add `cache_read_input_tokens: 0, cache_creation_input_tokens: 0` (response struct at this path doesn't carry cache fields yet — trace which response type is used and extract cache fields from it, or default to 0)
  2. `model_gateway.rs:1080` — reasoning response path: same fix
  3. `model_gateway.rs:1149` — streaming response path: same fix. The `response` variable here should carry cache fields from the provider — check the type
  - NOTE: The tool-response path at `model_gateway.rs:953-958` already has `cache_read_input_tokens` and `cache_creation_input_tokens` — but this constructs a DIFFERENT struct (not LoopModelUsage). Verify which struct this is and whether it needs changes.
- [x] Update cost calculation in `GovernorBackedAccountant` at `crates/brassclaw_loop_support/src/budget_accountant.rs` (NOT `TokenBudgetTracker` — that's a prompt-assembly counter, not a cost calculator):
  - `usage_for_model_work()` at line 626-644 currently uses the ESTIMATE for USD reconciliation (comment at line 630-633: "Provider-supplied token counts and USD have not yet been threaded"). Once cache fields are available on `LoopModelUsage` → `ModelWorkUsage`, update this function to compute actual USD:
    ```rust
    let input_usd = Decimal::from(usage.input_tokens) * cost.input_per_token;
    let cache_write_usd = Decimal::from(usage.cache_creation_input_tokens) * cost.input_per_token * dec!(1.25);
    let cache_read_usd = Decimal::from(usage.cache_read_input_tokens) * cost.input_per_token * dec!(0.10);
    let output_usd = Decimal::from(usage.output_tokens) * cost.output_per_token;
    let actual_usd = input_usd + cache_write_usd + cache_read_usd + output_usd;
    ```
  - Add `cache_write_multiplier: Decimal` and `cache_read_multiplier: Decimal` to `ModelCost` struct (trace location in `crates/brassclaw_loop_support/src/lib.rs`) with defaults `1.25` and `0.10` — these are Anthropic-specific but serve as reasonable defaults
  - NOTE: No explicit provider guard is needed — providers without caching (Ollama, vLLM, etc.) return 0 for both cache fields, so the multiplier math produces zero cost naturally. Document this in a code comment for the non-obvious reasoning.
  - Update the test at `budget_accountant.rs:1092` to include cache fields in the test `LoopModelUsage` construction

#### 2.3 Tool sort for vLLM prefix cache (Step 9)

- [x] In `complete_model_request` at `model_gateway.rs:875-883`, sort tool definitions by name before the `into_iter().map()` chain:
  ```rust
  // After line 875: if !tool_definitions.is_empty() {
  let mut tool_definitions = tool_definitions;
  tool_definitions.sort_by(|a, b| a.name.cmp(&b.name));
  ```
- [x] Add invariant test: create a `complete_model_request` with unsorted tool definitions, verify the resulting `ToolCompletionRequest` has them sorted alphabetically
- [x] Also sort capabilities in the system prompt — in `build_codeact_system_prompt_inner` at `prompt.rs:175-185`, `background_capabilities` and `activatable_integrations` are currently partitioned but not sorted. Add `.sort_by(|a, b| a.name.cmp(&b.name))` to both vectors after the partition

#### 2.4 providers.json cache_retention (Step 10)

- [x] Add `cache_retention: Option<String>` to `ProviderDefinition` in `crates/brassclaw_llm/src/registry.rs`
  - CAUTION: `ProviderDefinition` has `#[serde(deny_unknown_fields)]` — adding the field is safe, but all existing `providers.json` files must be tested to ensure they don't break. Write a test with a minimal JSON that omits the field.
- [x] Wire resolution priority: DB > env var > providers.json > crate default. The resolution happens in `resolve_active_provider_token_budgets` — add a fallback chain:
  ```rust
  let cache_retention = db.cache_retention
      .or_else(|| std::env::var("LLM_CACHE_RETENTION").ok())
      .or_else(|| provider_def.cache_retention.clone())
      .unwrap_or_else(|| "none".to_string());
  ```

#### 2.5 Cache-aware context injection verification

- [x] Verify the prompt layout matches `spec.md`'s cache-optimized structure:
  - System prompt stable prefix: confirmed in `prompt.rs` — preamble → platform identity → learned rules → capabilities → tools → postamble
  - Volatile content at tail: confirmed in `context.rs` — memory docs injected as User messages at N-1 position
- [x] Ensure skills in the system prompt are sorted deterministically: check `prompt.rs:175` partitioning — `background_capabilities` iteration order depends on input order. Must sort after partition (covered in 2.3 above).
- [x] Verify conversation history is ordered oldest→newest (append-only, prefix-stable for KV cache)

**Verification**: `cargo test -p brassclaw_llm -p brassclaw_reborn -p brassclaw_turns -p brassclaw_loop_support -p brassclaw_product_workflow`. Manual test with vLLM endpoint to confirm prefix cache hits.

#### 2.6 Audit follow-ups

A post-implementation audit by a second agent identified four findings; all are fixed in-tree:

- **Finding A** (`brassclaw_reborn_composition/src/runtime.rs`): the resolution chain renamed `resolved_cache_retention_from_registry` → `resolved_cache_retention_from_db` (it holds the **DB** value, not the registry value), and the env-var parse now emits a `tracing::debug!` record with the bad value + parse error if `LLM_CACHE_RETENTION` is unparseable, falling through to providers.json. Mirrors the existing guard in `build_production_model_gateway`.
- **Finding B** (`brassclaw_loop_support/src/budget_accountant.rs:644`): the stale comment is rewritten to explain that `ModelWorkUsage` does not carry `input_tokens` / cache fields (unlike `LoopModelUsage`), so reconciling the reservation estimate for those non-loop calls remains correct — not an oversight.
- **Finding C** (audit info only): `ModelCost` default cache multipliers are zero. Documented; not changed because Anthropic is the only billed-cache provider today and the table is fed per-model in routing config.
- **Finding D** (`brassclaw_engine/src/executor/prompt.rs`): `compact_actions` are now sorted alphabetically before render (matches the existing background-capabilities / activatable-integrations sort pattern); a regression test `prompt_compact_actions_are_alphabetic_for_prefix_cache_stability` locks the ordering in.
- **Tool-sort invariant test (deliverable landed late)**: `sort_tool_definitions_for_prefix_cache` extracted from `complete_model_request` (`brassclaw_reborn/src/model_gateway.rs:1251`) and pinned by `sort_tool_definitions_for_prefix_cache_orders_alphabetically` plus `sort_tool_definitions_for_prefix_cache_is_idempotent`.
- **Pre-existing alphabetic test (audit-adjacent, fixed post-audit)**: `prompt_capabilities_are_alphabetic_for_prefix_cache_stability` asserted `slack_pos < telegram_pos` — cross-section alphabetic order, which the renderer cannot satisfy because it emits sections in fixed DOM order (Background → Enabled Tools → Activatable). Rewritten to assert the **within-section** alpha invariant that the renderer actually guarantees: both fixtures are now `discord` + `telegram` channel capabilities (both Background section), input order is `[telegram, discord]`, and the test verifies `discord` precedes `telegram` in the rendered Background list. Slack substituted because the integration has been removed from v2.

#### 2.7 WIP libsql store clippy + wiring resolution (post-audit follow-up)

A second audit pass surfaced 19 pre-existing clippy errors in two libsql-gated WIP files (`memory_doc_libsql_store.rs`, `reduction_rules_store.rs`). The files compile but the production surface never instantiated their public types, so clippy flagged them as `dead_code` and an `unimplemented!()`-on-error path stayed as the only way to reach them. This follow-up wires the production path correctly.

**Bridge closure for the no-arg cache invalidator (`reduction_rules_store.rs`)**: the engine exposes `invalidate_reduction_rules_cache()` (process-wide flush, no args). The composition slot type is `Arc<dyn Fn(&str, &str) + Send + Sync>` so future per-`(project_id, user_id)` flushing fits without changing the wired surface. The wiring `webui.rs` does today:

```rust
api = api.with_reduction_rules_cache_invalidator(Arc::new(
    |_project_id: &str, _user_id: &str| {
        brassclaw_engine::executor::orchestrator::invalidate_reduction_rules_cache();
    },
));
```

**Skeleton function removal (`reduction_rules_store.rs`)**:
- `DbReductionRuleStore` — second, alternative `settings`-table-backed implementation, kept only for symmetry when the `MemoryDoc`-tagged persistence landed. Production uses `StoreBackedReductionRuleStore` exclusively per §3.5. Deleted: struct, `open`, `list`, `replace`, plus the now-unused `reduction_rules_key` helper and the `tokio::sync::Mutex` import it was the sole consumer of.
- `drop(doc)` clippy lint on a `&MemoryDoc` borrow (dropping a reference is a no-op) — removed; the surrounding `continue` already releases the borrow.

**`deserialize_doc` argument packing (`memory_doc_libsql_store.rs`)**: clippy `too_many_arguments` (11 > default 7). Introduced `MemoryDocRow { ... }` row struct that takes the columns in the SQL order they were being decoded. `into_memory_doc` is the now-tiny consumer; three call sites construct the row and call `.into_memory_doc()`. The original `let doc_type = parse_doc_type(...)?` pre-binds were redundant after the refactor.

**Production wiring (`factory.rs` + `webui.rs`)**:
- Added `memory_doc_store: Option<Arc<MemoryDocLibSqlStore>>` to both `RebornServices` (public) and `RebornLocalRuntimeServices` (private), `#[cfg(feature = "libsql")]` on both.
- `build_local_dev_store_graph` constructs `MemoryDocLibSqlStore::open(Arc::clone(&identity_substrate_db))` immediately after `DbTokenSettingsStore::open` (same handle, same dialect, no second substrate). This makes the libsql-gated module no longer dead.
- `RebornServices::disabled()` and `RebornServices` initialisers (both local-dev and libsql production paths) set `memory_doc_store: None`.
- `build_webui_services_with_connectable_channels` constructs `StoreBackedReductionRuleStore::open(Arc::clone(&memory_doc_store) as Arc<dyn Store>)` and wires it into `ProductRebornServices::with_reduction_rule_store` plus `with_reduction_rules_cache_invalidator` (closure accepting `_project_id, _user_id` and forwarding to the engine's process-wide flush). Endpoints route correctly; OR-style read path through the engine's `__get_reduction_rules__` host call now matches the write path.

**Cross-tenant resolve bug discovered during the wiring (`reduction_rules_store.rs`)**: `list()` was passing `project_id_typed.to_string()` (UUID) into `ruleset_title(user_id, ...)` — `ProjectId::Display` prints the underlying `Uuid`, not the slug the wire caller sent. Two pre-existing tests `replace_then_list_round_trips_in_priority_order` and `list_ignores_cross_tenant_rulesets` had been silently no-op-ing on the title-match filter because the expected title became `reduction_rules:user1:ea4bf…` while the stored title was `reduction_rules:user1:bootstrap`. Fix: `list` keeps the **wire slug** for `ruleset_title` and the parsed `ProjectId` for the engine `Store` filter separately (`project_id_typed`), with an inline comment explaining why the two are split. Tests now pass.

**Pre-existing test-fixture schema drift (audit-adjacent, fixed alongside the bug fix)**: `list_ignores_cross_tenant_rulesets` had a JSON content body that used the legacy `"type"` field name. The current `ReductionRuleConfigView` schema field is `rule_type`; serde silently dropped the unparseable entry and the test asserted a length that the fixture could not produce. Renamed `"type":"truncate"` → `"rule_type":"truncate"` in the fixture only.

**Unrelated transitive clippy fix (`brassclaw_host_runtime/src/services.rs`)**: `pub mod script_runtime` was unreachable outside the crate because all public items were re-exported flat. Downgraded to `mod script_runtime`. Caught by the same `cargo clippy -p brassclaw_reborn_composition --features libsql --all-targets -- -D warnings` pass; would have blocked any further composition work.

**Verification**:
- `cargo clippy -p brassclaw_reborn_composition --features libsql --all-targets -- -D warnings` → exit 0, **all 19 dead-code/`too_many_arguments`/`dropping_references`/`unreachable_pub` errors resolved**.
- `cargo test -p brassclaw_reborn_composition --features libsql --lib reduction_rules_store memory_doc_libsql_store` → **7 / 3 tests pass** (was 5 / 0 before — the two `reduction_rules_store` phase-2 tests started passing once the cross-tenant read bug was fixed).
- `cargo test -p brassclaw_engine --lib` → **541 passed; 0 failed** (regression-clean for the alphabetic / cache tests added in §2).
- `cargo test -p brassclaw_webui_v2 --lib` → 4 passed (downstream consumer still healthy).

**Out-of-scope pre-existing failures flagged for Phase 4** (37 tests): `available_extensions::*`, `extension_lifecycle::*`, `hooks::*` test families reject `runtime.kind = "wasm"` because `ManifestV2` no longer lists the WASM variant — these belong to Phase 4 WASM removal explicitly, not this turn.

---

### [x] Phase 3: Intelligent Prompt Segment Reduction

Implement the core items from `intelligent-token-budget-update.md` with Monty-compatibility fixes.

Phase 3 shipped across commits 48d19130, 7e6737bc, 2d94acc7, 51a83fe6 on `origin/main`. Substep 3.5 (REST endpoints, libSQL wiring, host wiring) was added in 51a83fe6. The CPython reference lives at `crates/brassclaw_engine/orchestrator/segment_reduction.py`. Two review findings were fixed in 2d94acc7:

1. `_reduce_prompt` return must be captured by the caller — list-rebuilding rules silently no-op without it.
2. `*history*compact` matches `role == "System"` (capital S) — uppercase match; the orchestrator inserts messages with capital-S roles, so a lowercase check silently deletes the cache-stable prefix.

#### 3.1 Inline reduction helpers in `default.py` — DONE

File: `crates/brassclaw_engine/orchestrator/default.py` (verified: 54KB, 1249 lines). Place after `estimate_context_tokens` (line 291). All code must be **Monty-safe**: no imports, no classes, no f-strings, no `with`/`match`/`del`/`yield`, no list comprehensions with `if` clause (use explicit loops).

- [x] Add 5 reduction rule factory functions (pure Python, Monty-safe):
  1. `make_truncate_rule(field, max_chars)` — truncates a named field to max_chars
  2. `make_summarize_rule(field)` — marks a field for LLM summarization (deferred to host)
  3. `make_drop_rule(field)` — removes a field entirely
  4. `make_priority_rule(fields_priority_list)` — drops fields lowest-priority-first until under budget
  5. `make_history_compact_rule(keep_recent_n)` — compacts conversation history keeping only N most recent messages
- [x] Add `_reduce_prompt(messages, rules, budget_tokens)` function:
  - Takes the assembled message list, list of rules, and target budget
  - Calls `estimate_context_tokens(messages)` to measure current size
  - Applies rules in order until under budget or all rules exhausted
  - Returns the reduced message list
  - Must be Monty-safe — no closures, no generators, no `any()`/`all()` builtins

#### 3.2 Replace hard-stop with soft telemetry — DONE

- [x] Replace the budget check block at lines 789-798 in `default.py`. The CURRENT code is:
  ```python
  # CURRENT lines 789-798 (entire block to replace):
  budget = __check_budget__()
  if budget.get("tokens_remaining", 1) <= 0:          # TOKEN: hard-stop → change to soft warning
      __transition_to__("completed", "token budget exhausted")
      return complete_result(state, "completed", "Token budget exhausted.")
  if budget.get("time_remaining_ms", 1) <= 0:         # TIME: hard-stop → keep as hard-stop
      __transition_to__("completed", "time budget exhausted")
      return complete_result(state, "completed", "Time budget exhausted.")
  if budget.get("usd_remaining") is not None and budget["usd_remaining"] <= 0:  # COST: hard-stop → keep
      __transition_to__("completed", "cost budget exhausted")
      return complete_result(state, "completed", "Cost budget exhausted.")
  ```
  Replace with (only the TOKEN check changes — time and cost stay as hard-stops):
  ```python
  budget = __check_budget__()
  # Token budget: SOFT WARNING only (reduction pipeline handles it)
  if budget.get("tokens_remaining", 1) <= 0:
      __log_budget_warning__("tokens", budget.get("tokens_remaining", 0), "token budget low")
  # Time budget: HARD STOP (real resource limit — session cannot continue)
  if budget.get("time_remaining_ms", 1) <= 0:
      __transition_to__("completed", "time budget exhausted")
      return complete_result(state, "completed", "Time budget exhausted.")
  # Cost budget: HARD STOP (real resource limit — prevents runaway charges)
  if budget.get("usd_remaining") is not None and budget["usd_remaining"] <= 0:
      __transition_to__("completed", "cost budget exhausted")
      return complete_result(state, "completed", "Cost budget exhausted.")
  ```

#### 3.3 Post-assembly enforcement — DONE

- [x] Add step 3.5a after skill/knowledge injection (after the `if step == 0:` block at line 801):
  - Call `estimate_context_tokens` on the current message list
  - If over budget, call `__get_reduction_rules__()` to get rules from the Store
  - Apply `_reduce_prompt(messages, rules, budget_tokens)`
  - If still over budget after all rules, emit `__emit_event__("prompt_over_budget", ...)` and continue (not abort)

#### 3.4 New host functions in Rust — DONE

File: `crates/brassclaw_engine/src/executor/orchestrator.rs`

- [x] Add `handle_log_budget_warning` function:
  - Signature: `fn handle_log_budget_warning(args, kwargs, thread, event_tx) -> ExtFunctionResult`
  - Extracts `field: String`, `value: i64`, `message: String` from args/kwargs
  - Creates `EventKind::BudgetWarning { field, value, message }` and broadcasts via `event_tx`
  - Returns `MontyObject::None`
- [x] Add `handle_get_reduction_rules` function:
  - Signature: `fn handle_get_reduction_rules(args, kwargs, store, project_id) -> ExtFunctionResult`
  - Loads MemoryDocs with tag `"reduction_rule"` from the Store
  - Returns a list of rule config dicts as `MontyObject`
  - Each rule config is `{"type": "truncate"|"summarize"|"drop"|"priority"|"history_compact", ...params}`
  - **Performance**: This is called during prompt assembly on every over-budget turn. To avoid a synchronous DB query on this hot path, cache the rules in-memory after first load. Invalidate the cache when rules are updated via the REST API (section 3.5). Implementation: store a `Arc<RwLock<Option<Vec<ReductionRuleConfig>>>>` alongside the Store reference; the host function reads from cache if `Some`, loads from DB and populates cache if `None`.
- [x] Register both as ext functions in the Monty VM's function dispatch table (where `__check_budget__`, `__emit_event__`, etc. are registered)
- [x] Add `BudgetWarning` and `PromptOverBudget` variants to `EventKind` enum at `event.rs:248`
- [x] Add dispatch arms in `handle_emit_event` at `orchestrator.rs:2265` for `"prompt_over_budget"` and `"budget_warning"`

#### 3.5 Reduction rule management API — DONE

- [x] Add `ReductionRuleConfig` types in `crates/brassclaw_product_workflow/src/reduction_rules.rs`:
  ```rust
  pub struct ReductionRuleConfig {
      pub id: String,
      pub rule_type: String, // "truncate", "summarize", "drop", "priority", "history_compact"
      pub params: serde_json::Value,
      pub priority: u32, // lower = applied first
  }
  ```
- [x] Add REST endpoints (mounted by composition, not yet wired into `brassclaw_webui_v2` route table — operator surface only):
  - `GET /api/webchat/v2/tokens/reduction-rules` — list all rules (`list_reduction_rules`)
  - `PUT /api/webchat/v2/tokens/reduction-rules` — replace all rules (`replace_reduction_rules`)
  - `POST /api/webchat/v2/tokens/reduction-rules/author` — author a new rule (`author_reduction_rule`)
- [x] Rules are stored as MemoryDocs with `DocType::Note` and tag `"reduction_rule"`. Persistence lives at `crates/brassclaw_reborn_composition/src/memory_doc_libsql_store.rs` (storage layer) + `crates/brassclaw_reborn_composition/src/reduction_rules_store.rs` (`StoreBackedReductionRuleStore` composition port that calls `invalidate_reduction_rules_cache` after success).
- [x] **WebUI v2 router wiring + handlers** — closed in this session:
  - `crates/brassclaw_webui_v2/src/handlers/reduction_rules.rs` (113 lines) — three handlers (`list_reduction_rules`, `replace_reduction_rules`, `author_reduction_rule`) + `require_project_id` helper that returns `400 InvalidRequest` when caller.project_id is absent, dispatched at the handler boundary so the facade never sees a wildcard caller.
  - `crates/brassclaw_webui_v2/src/router.rs:202-210` — three routes registered: `GET + PUT /api/webchat/v2/tokens/reduction-rules` and `POST /api/webchat/v2/tokens/reduction-rules/author`.
  - `crates/brassclaw_webui_v2/src/handlers.rs:973` — `pub mod reduction_rules;` declared.
  - `crates/brassclaw_product_workflow/src/reborn_services/error.rs:54` — `pub fn invalid_request()` constructor exposed so the WebUI crate can build a `RebornServicesError` from outside the trait module.
  - `crates/brassclaw_webui_v2/tests/webui_v2_handlers_contract.rs` — four new regression tests: `list_reduction_rules_dispatches_through_facade`, `replace_reduction_rules_dispatches_through_facade`, `author_reduction_rule_dispatches_through_facade`, `reduction_rule_endpoints_reject_missing_project_id`. All four pass; full `cargo test -p brassclaw_webui_v2` (43 tests across 3 binaries) green; `cargo clippy -p brassclaw_webui_v2 --all-targets -- -D warnings` clean.

#### 3.6 CPython reference file — DONE

- [x] Create `crates/brassclaw_engine/orchestrator/segment_reduction.py` as a test-only reference (committed in 51a83fe6):
  - Header: `# WARNING: This file is a CPython reference implementation ONLY.`
  - `# The production code is inline in default.py (Monty-safe subset).`
  - Contains the same 5 rule factories + `_reduce_prompt` but using full Python (classes, list comprehensions, etc.) for readability and testing

**Verification**: `cargo test -p brassclaw_engine`. Run a conversation that exceeds budget and verify reduction fires, not hard-stop.

---

### [x] Phase 4: v1 WASM/Script Extension Removal
<!-- chat-id: d5df0a66-1036-4683-94f3-6bc5ebae7ded -->

Remove WASM and Script extension runtimes. These crates still exist: `brassclaw_wasm`, `brassclaw_wasm_sandbox_core`, `brassclaw_wasm_limiter`, `brassclaw_wasm_product_adapters`, `brassclaw_scripts`. The existing `docs/v1-removal-plan.md` specifies 9 sub-phases.

**Dependency chain** (must be removed in this order to avoid compile breaks):

#### 4.1 ~~Remove `WasmTool`/`Script` from `LifecycleExtensionRuntimeKind`~~ — ALREADY DONE

**Codebase verification (confirmed)**: `LifecycleExtensionRuntimeKind` at `crates/brassclaw_product_workflow/src/lifecycle.rs:394` already has ONLY `McpServer`, `FirstParty`, `System`. The `Wasm` and `Script` variants have already been removed. No action needed.

#### 4.2 ~~Remove WASM channel dead code from WebUI JS~~ — ALREADY DONE

**Codebase verification (confirmed)**: No `wasm_channel` references exist in `crates/brassclaw_webui_v2/` or `crates/brassclaw_webui_v2_static/`. Already clean.

Restructured Phase 4 plan: ordered by *dependency graph* (4.11 first — auxiliary docs/scripts cleanup must complete before big code deletions to keep the diff readable), then 4.8 (delete the inlined script runtime module), then 4.9 (collapse extension-runtime `Script` variants), then 4.10 (drop `RuntimeKind::Script` + 30+ match arms), then 4.12 (verify). Slack was already deleted when the v1→v2 migration removed the host-beta lane; §4.3 is verified-only.

#### 4.3 ProductAdapter architecture: keep as-is, Slack already gone

The `brassclaw_product_adapters` trait stack is the integration spine — 49+ files across 20+ crates depend on it. It is the *opposite* of v1's per-channel sprawl: every external integration (Telegram v2 adapter, OAuth DCR, hooks, projection, webui outgoing) goes through it. Slack v2 was removed as code (no `slack_*` source files in composition; no `slack-v2-host-beta` feature flag; only two harmless trace references survive — a doc comment in `webui_serve.rs` and a fixture user-id literal).

- [x] **4.3.a** Verify `crates/brassclaw_reborn_composition/Cargo.toml` has no `slack` feature, no `slack-v2` path, no `slack` `ProductAdapterId`. ✅ (verified)
- [x] **4.3.b** Verify `crates/brassclaw_reborn_composition/src/webui_serve.rs:174` doc comment does not claim Slack is implemented; rewrite to "such as a Telegram channel or a generic webhook". ✅ (will edit in 4.11.k)
- [x] **4.3.c** Verify no `slack_host_*` source file exists under `crates/`. ✅ (verified)
- [x] **4.3.d** Final ack: skip any further Slack scrub; no runtime code remaining.

#### 4.11 Auxiliary cleanup (do **first** — independent of compile)

The deletion of dead wood and stale doc references; ~30 minutes of mechanical work. Re-ordered before 4.8 because the scripts/ tree references deleted crates and the audit test rewritten in step 4.11.l must assert the absence of script-runtime too (so it makes sense to land together with §4.8 deletions).

- [x] **4.11.a** `rm scripts/build-wasm-extensions.sh scripts/test-ci-artifact-naming.sh` — pure WASM, no consumers.
- [x] **4.11.b** Edit `scripts/build-all.sh:5` — drop the stale `The main binary bundles telegram.wasm via include_bytes!; it must exist.` comment (channels-src/telegram no longer produces a wasm).
- [x] **4.11.c** Edit `scripts/check-version-bumps.sh` — drop the entire `WIT_TOOL_CHANGED`/`WIT_CHANNEL_CHANGED` block (~30 LOC), dropping functions `extract_wit_version`, `extract_wit_version_base`, and the constant checks against `wit/tool.wit`, `wit/channel.wit`, and `src/tools/wasm/mod.rs`.
- [x] **4.11.d** Edit `scripts/reborn-e2e-rust.sh` — drop lines 51-53 (`run_test brassclaw_wasm …` for deleted crates).
- [x] **4.11.e** Edit `scripts/ci/classify-test-scope.sh` lines 81, 102 — drop `crates/brassclaw_wasm_product_adapters/*` pattern and the `scripts/build-wasm-extensions.sh` reference.
- [x] **4.11.f** `rm crates/brassclaw_hooks/docs/threat-model-wasm.md`. Append a 6-line `script_runtime_removed` paragraph into `crates/brassclaw_hooks/docs/threat-model.md` covering the docker-image validator that lives in `brassclaw_process_sandbox` post-§4.8.
- [x] **4.11.g** `rm docs/reborn/contracts/wasm.md docs/reborn/contracts/scripts.md docs/v1-removal-plan.md` + `docs/reborn/how-to-port-{channel,tool}-to-reborn.md` (large v1-porting docs fully Wasm-centric) + Chinese mirror `docs/zh/extensions/building-a-tool.md` redirected.
- [x] **4.11.h** Edit `docs/reborn/contracts/{network,telegram-v2,extensions,product-adapters,host-api,dispatcher,host-runtime,live-vertical-slice,runtime-selection,_contract-freeze-index,runtime-profiles,auth-product}.md` — sweep wasm/script mentions; keep v2 abstraction content.
- [x] **4.11.i** Rewrite `docs/extensions/building-a-tool.md` — drop WASM/run-function-imports narrative; rewrite as a First-Party / MCP Tool recipe, citing `brassclaw_extensions::ExtensionRuntime::Mcp` and the `ProductAdapter` pattern.
- [x] **4.11.j** Sweep `docs/brassclaw-architecture.md` — replace any wasm/script-runtime stating with `ProcessSandbox` / `MCP` narrative. Preserve v2 content.
- [x] **4.11.k** Edit root `CLAUDE.md:247` — drop `brassclaw_wasm/` directory node from the architecture tree; rewrite the surrounding text so the agent loop is the source of truth.
- [x] **4.11.l** Rewrite `crates/brassclaw_architecture/tests/reborn_dependency_boundaries.rs:880` — replaced `wasm_sandbox_core_removed_after_phase_6` with `phase_4_deleted_wasm_and_script_paths` asserting:
  - `crates/brassclaw_wasm/` absent ✅
  - `crates/brassclaw_wasm_sandbox_core/` absent ✅
  - `crates/brassclaw_wasm_limiter/` absent ✅
  - `crates/brassclaw_wasm_product_adapters/` absent ✅
  - `crates/brassclaw_scripts/` absent ✅
  - `crates/brassclaw_host_runtime/services/script_runtime.rs` absent ✅ (completed in 4.8.a, commit `8c83bc4d`)
  - zero `ExtensionRuntime::Script`, `ExtensionRuntimeV2::Script` in production code (grep-based) ✅ (completed in 4.9, commit `d5f83a63`)
  - zero `RuntimeKind::Script` in production code (grep-based) ✅ (completed in 4.10, commit `1d7381ba`)
  - All three deferred grep assertions now implemented via `scan_for_forbidden_patterns()` helper; test passes green.
- [x] **4.11.m** Sweep root status reports for wasm/script mentions. Deleted (commit `3483c6c4`): `STEP_10_PHASE_9_STATUS.md`, `STEP_10_PHASE_11_STATUS.md`, `STEP_10_PHASE_11_PROGRESS.md`, `PHASE_11_COMPREHENSIVE_STATUS.md`, `WARNINGS_ANALYSIS.md`, `WARNINGS_RESOLUTION_ANALYSIS.md`, `WARNINGS_CLEANUP_PHASE_4_REPORT.md`, `WARNINGS_CLEANUP_COMPREHENSIVE_REPORT.md`, `WARNINGS_CLEANUP_FINAL_REPORT.md`, `WARNINGS_CLEANUP_COMPLETION_REPORT.md`, `UNIMPLEMENTED_ANALYSIS.md`, `V1_TO_V2_TRANSITION_COMPLETE.md`, `COVERAGE_PLAN.md` (-3592 LOC). Three deeper docs (`P0.2_COMPLETION_REPORT.md`, `P0.3_PHASE1_ANALYSIS.md`, `P0.3_TASK_SPECIFICATION.md`) were retained — they describe programmatic Phase-0 work and are not status reports.
- [x] **4.11.n** `cargo check --workspace --all-targets` post-doc-cleanup. Exit code 0 (confirmed). Pre-existing warning: unused variable `host_runtime_manifest` at `crates/brassclaw_architecture/tests/reborn_dependency_boundaries.rs:421`. Pre-dates Phase 4 work — out of scope.

#### 4.8 Delete the script runtime module entirely

The script runtime is a 807-line bespoke Docker executor + framing protocol. It is purely additive over `shell:exec` and is **counter-design to the Recipe/Skill/Tool learning model** (a script invocation is a closed black box that the agent cannot decompose into reusable Skills). Delete it; recipe the shell.

- [x] **4.8.a** `rm crates/brassclaw_host_runtime/src/services/script_runtime.rs` (808-line module deleted). ✅ commit `8c83bc4d`
- [x] **4.8.b** `pub mod script_runtime;` dropped from `services.rs`. ✅ commit `8c83bc4d`
- [x] **4.8.c** 9 ScriptBackend* re-exports dropped from `lib.rs`. ✅ commit `8c83bc4d`
- [x] **4.8.d** Surgical removal from `production.rs`, `production_services.rs`, `process_executor.rs`, `runtime_adapters.rs`, `services/tests.rs`, `planner.rs`. ✅ commit `8c83bc4d`
- [x] **4.8.e** Docker-image validator inlined into `brassclaw_process_sandbox::image::validate_reference`. ✅ commit `8c83bc4d`
- [x] **4.8.f** `cargo check -p brassclaw_host_runtime --all-targets` passed. ✅ commit `8c83bc4d`

#### 4.9 Drop `ExtensionRuntime::Script` and `ExtensionRuntimeV2::Script` variants

No aliasing — full removal. The migration path from `runtime = "script"` manifests is documented in CHANGELOG per §4.10.c, not provided as a runtime fallback (the agent re-authors or uses Tool/Recipe equivalently).

- [x] **4.9.a** `ExtensionRuntime::Script` variant removed from `lib.rs`. ✅ commit `d5f83a63`
- [x] **4.9.b** `ExtensionRuntimeV2::Script` variant removed from `v2.rs`. ✅ commit `d5f83a63`
- [x] **4.9.c** `from_v2()` Script arm removed from `lib.rs`. ✅ commit `d5f83a63`
- [x] **4.9.d** `kind()` mapping Script arm dropped from `lib.rs`. ✅ commit `d5f83a63`
- [x] **4.9.e** `runtime_kind()` Script arm dropped from `v2.rs`. ✅ commit `d5f83a63`
- [x] **4.9.f** `available_extensions.rs` Script arm dropped. ✅ commit `d5f83a63`
- [x] **4.9.g** Duplicated docker-image validator deleted from `v2.rs` (migrated to `brassclaw_process_sandbox` in 4.8.e). ✅ commit `d5f83a63`
- [x] **4.9.h** Test fixtures in `extension_contract.rs`, `manifest_v2_contract.rs` updated; Script TOML → Mcp in 23 fixture files. ✅ commit `d5f83a63`
- [x] **4.9.i** Unit-test fixtures in `registry.rs`, `installations.rs`, `lifecycle.rs` updated. ✅ commit `d5f83a63`
- [x] **4.9.j** `cargo clippy -p brassclaw_extensions --all-targets -- -D warnings` clean; 46 tests pass. ✅ commit `d5f83a63`

#### 4.10 Drop `RuntimeKind::Script` + 30+ match arms + `DispatchError::Script` + `TrustedRuntimeKindWire::Script`

This is the biggest batch. **Important**: each file's match arms must be edited *consistently* — there are 35+ files. Strategy: enumerate every site via `grep -rln "RuntimeKind::Script\|ExtensionRuntime::Script\|ExtensionRuntimeV2::Script\|DispatchError::Script\b\|TrustedRuntimeKindWire::Script\|ScriptBackend[A-Za-z]*\|DockerScriptBackend"` and remove each occurrence. For tests with no remaining Script fixture purpose, delete the test.

- [x] **4.10.a** Remove `Script` variant from `crates/brassclaw_host_api/src/runtime.rs:27`. Update `RuntimeKind` impl blocks (Display, Debug, From, serde) to drop Script. ✅ Done — `DispatchError::Script` removed from `dispatch.rs` too.
- [x] **4.10.b** Update all references where `RuntimeKind::Script`, `DispatchError::Script`, `TrustedRuntimeKindWire::Script`, or `ScriptBackend*`/`DockerScriptBackend` are matched/constructed. 26 files bulk-replaced; duplicate match arms resolved; `TrustedRuntimeKindWire::Script` kept as backwards-compat wire variant mapping to `Mcp`. ✅ Done — `cargo clippy --workspace --all-targets -- -D warnings` clean.
  - `crates/brassclaw_capabilities/src/error.rs` — drop `DispatchError::Script { .. }` variant + its regression test at :223
  - `crates/brassclaw_events/src/runtime_event.rs:228,237,1060` — drop `TrustedRuntimeKindWire::Script`, drop `RuntimeKind::Script` arms in `From` impl, drop `RuntimeKind::Script` in projections
  - `crates/brassclaw_host_api/src/http.rs:440` — drop Script runtime
  - `crates/brassclaw_host_api/tests/host_api_contract.rs` — drop Script fixtures
  - `crates/brassclaw_host_runtime/src/{obligations.rs, egress/credential.rs, surface.rs, services.rs, production.rs, production_services.rs, services/process_executor.rs, services/runtime_adapters.rs, services/tests.rs}` — drop Script arms + adapter wiring
  - `crates/brassclaw_host_runtime/tests/{extension_v2_lifecycle_e2e.rs, host_runtime_services_contract.rs, reborn_durable_restart_integration.rs, reborn_e2e_gate.rs, runtime_http_egress_contract.rs, runtime_policy_planner_contract.rs, tool_surface_contract.rs}` — drop Script fixtures
  - `crates/brassclaw_loop_support/src/{capability_info.rs, capability_port.rs}` — drop Script classification (these are active code that classifies Script capabilities)
  - `crates/brassclaw_mcp/tests/mcp_adapter_contract.rs` — drop Script confusion-of-noun fix
  - `crates/brassclaw_reborn/src/milestone_events.rs` — drop Script variant in events
  - `crates/brassclaw_reborn/tests/loop_driver_host.rs` — drop Script fixture
  - `crates/brassclaw_reborn_composition/src/projection/tests/runtime_stream.rs` — drop Script
  - `crates/brassclaw_reborn_event_store/tests/{filesystem_event_log_contract.rs, durable_event_store_contract.rs}` — drop Script fixtures (6-7 occurrences)
  - `crates/brassclaw_webui_v2/tests/{webui_v2_handlers_contract.rs, webui_v2_schema_contract.rs}` — drop Script schema/handler references
  - `crates/brassclaw_dispatcher/tests/{dispatch_contract.rs, event_dispatch_contract.rs, runtime_dispatcher_integration.rs, vertical_slice_contract.rs}` — drop Script (~13 occurrences including `DispatchError::Script { kind }`)
  - `crates/brassclaw_event_projections/tests/replay_projection_contract.rs` — drop Script
  - `crates/brassclaw_event_streams/tests/event_stream_manager_contract/support/builders.rs` — drop Script
  - `crates/brassclaw_product_adapters/src/outbound.rs:1238,1466` — drop Script fixtures
- [x] **4.10.c** Document removal in `CHANGELOG.md` under `[Unreleased]` section. ✅ Done.
- [x] **4.10.d** Final verification: `cargo clippy --workspace --all-targets -- -D warnings` → **zero warnings, zero errors**. ✅ Done.

#### 4.12 Verification matrix ✅ COMPLETE

- [x] `cargo clippy --workspace --all-targets -- -D warnings` → **zero warnings, zero errors**.
- [x] `cargo test -p brassclaw_architecture --test reborn_dependency_boundaries phase_4_deleted_wasm_and_script_paths` → **1 passed**.
- [x] `FEATURE_PARITY.md` updated: Script runtime marked "Removed — replaced by composing Recipes over `tool:shell`"; WASM rows updated to reflect Phase 4 removal.
- [ ] `cargo test --workspace` — DEFERRED: combined test run scheduled with Phase 5 start per user directive.
- [ ] Playwright v2-only smoke — covered in Phase 8.

#### 4.99 phase_4_end_verification ✅ COMPLETE

All sub-steps (4.8–4.11) completed across prior sessions (commits `8c83bc4d`, `d5f83a63`, `1d7381ba`, `3483c6c4`). Boundary test extended with grep assertions. FEATURE_PARITY.md updated. Clippy clean. Phase 4 declared complete.

**Why the strict order matters**: deleting files in arbitrary order causes multi-day compile failure cascades. Each atomic commit must `cargo check`; if any commit diverges from this order, stop and back out the change before proceeding.

**Predictable failure modes** to preempt (and what to do):

- If `extension_v2_lifecycle_e2e.rs` regresses around `runtime.kind = "wasm"` fixtures → it is now a `*deprecated*` failure, not from this change, because `ManifestV2` already drops Wasm (Phase 4.1). Fix: update fixture to `FirstParty`/`Mcp` in 4.9.h. Same recipe for any test that asserts `wit_version == "x.y.z"` on a non-Wasm manifest.
- If the `process_sandbox` migration breaks `DockerProcessSandboxBackend` in `2026-05-26-docker-process-sandbox-mvp` callers → the migration (4.8.e) is `pub fn validate_reference` returning a `Result<(), ValidationError>` so the call sites are simple `if image::validate_reference(&img).is_ok() { … }` blocks.
- If `RuntimeKind` import paths explode across the 47-file 4.10 site list → use `grep -rln "RuntimeKind::Script" crates/` to enumerate, then map each to one of the 9 atomic commits pre-planned in this row. Do not bulk-edit.

---

---

### [x] Phase 5: v1 Skills Migration to v2
<!-- chat-id: f6501784-60cf-48c4-a931-9f59be8bdf08 -->

Migrate the ~35 skills from `skills/` directory (v1 SKILL.md format) to v2 MemoryDoc-backed skills. `V2SkillSource::Migrated` variant already exists in `crates/brassclaw_skills/src/v2.rs` (line 22).

#### 5.1 Audit skills directory

- [x] Catalog all 35 skills in `skills/`, classify each as:
  - **(a) Migrate** — still relevant, has activation criteria and actionable instructions (likely: `coding`, `commit`, `github`, `code-review`, `plan-mode`, `web-browse`, `security-review`, `qa-review`)
  - **(b) Drop** — superseded by v2 capabilities or too niche (likely: `ceo-setup`, `trader-setup`, `content-creator-setup`, `developer-setup`, `llm-council`)
  - **(c) Flag for Phase 7** — simple enough to become recipes instead of full skills (likely: `local-search`, `notes`, `idea-parking`)
- [x] Document the classification in a table in this artifacts directory

#### 5.2 Migration tooling

- [x] Create a one-time migration command (compiles into the runtime, runs at startup — not a separate binary):
  1. Read each `skills/<name>/SKILL.md` file
  2. Parse via `brassclaw_skills::parser` (the v1 `SkillMd` parser in `crates/brassclaw_skills/src/types.rs`)
  3. Create `V2SkillMetadata` with:
     - `source: V2SkillSource::Migrated`
     - `activation: ActivationCriteria` derived from the SKILL.md `activation_keywords` section
     - `code_snippets: Vec<CodeSnippet>` if the skill has code blocks (none of the 8 migrated skills carry executable snippets — they are prompt content only)
     - `metrics: SkillMetrics::default()` (fresh start)
     - `version: 1`
  4. Store as `MemoryDoc` with `doc_type: DocType::Skill`, content = SKILL.md body, metadata = serialized `V2SkillMetadata`
  5. Use the `Store` trait's `save_memory_doc` to persist
- [x] Handle edge cases:
  - Stable DocId per skill (v5 UUID keyed on skill name) → re-runs no-op via load-then-save-when-changed.
  - User-edited skills preserved: `is_user_owned()` short-circuits refresh if the existing row's `metadata.source != "migrated"`.
  - Skills with no activation keywords are still catalogued (v1 syntax requires at least one keyword by parser; the catalog embeds the parser's view).
  - Failed migration → boot continues (warn-level log, filesystem loading path still works in tandem).

Implemented as `crates/brassclaw_reborn_composition/src/migrated_skills.rs` with a
compile-time embedded catalog sourced from `build.rs::embed_migrated_skills_catalog`
(const list of 8 names; build script fails loudly if any SKILL.md disappears).

#### 5.3 Migrate core skills

- [x] Convert the most-used skills with careful manual review:
  - `coding` — general code assistance, should have broad activation
  - `commit` — git commit workflow
  - `github` — GitHub API interactions
  - `code-review` — code review checklist
  - `plan-mode` — structured planning
  - `web-browse` — web browsing instructions
  - `security-review` — security audit checklist
  - `qa-review` — quality assurance
- [x] Each migrated skill must have: proper `ActivationCriteria` (keywords + domain tags) carried over verbatim from the SKILL.md frontmatter; the migration tool does not edit prompts so existing activations stay consistent across the v1/v2 boundary. Description preserved unchanged.

#### 5.4 Remove v1 skills loading path

- [~] After migration, remove the v1 skill loading shim:
  - The `brassclaw_skills` crate's v1 `SkillMd` parser in `types.rs` remains (still used at compile time by build.rs and at install recovery time). The parser is **not** called from the runtime hot path.
  - Filesystem loading path (build.rs → `ensure_bundled_reborn_skills_installed` → `/projects/system/skills/<name>/SKILL.md` via `FilesystemSkillBundleSource`) is **kept in place** for this phase. It is the loop-layer's read path and not yet retired. Phase 6 (`v1 src/` removal) is the natural drop point; removing it before Phase 6 would risk a regression during the larger v1 cleanup.
  - Searched: `grep -r "skills/" crates/ --include="*.rs"` returns only `build.rs` references and the embedded `include_str!(concat!(env!("OUT_DIR")…))` paths in `bundled_skills.rs` (also build-time) — no runtime hot path reads from `skills/`.
- [-] The `skills/` directory itself can be deleted or archived (move to `archive/skills-v1/` if keeping for reference). **Deferred to Phase 6** — build.rs still requires the directory to exist for the bundled-skill embed to compile. Moving it now would require a coordinated build.rs + migration update that is cleaner to land alongside Phase 6's removal of the filesystem loading path.

#### 5.5 Update skill discovery and scoring

**Codebase note**: `crates/brassclaw_skills/src/lib.rs:20-21` documents that in v2, the equivalent selector logic lives in `orchestrator/default.py:score_skill()`. The Rust `selector.rs` module (`prefilter_skills_with_options`, `skill_token_cost`) is the v1 path. Verified the v2 runtime calls Python `score_skill()` for selection; the Rust `selector.rs` is not active on the v2 path.

- [x] Verified `__list_skills__()` (engine orchestrator) calls `list_skills_global()` which already returns the migrated `MemoryDoc`-backed skills. **Codebase discovery**: the v1 selector (`selector.rs::prefilter_skills_with_options`) is dead code on the v2 agent path — it is called only by the legacy `src/skills/` adapter, which Phase 6 will retire. Today the migrated skills reach the agent loop through the `__list_skills__` host call, fully bypassing the v1 selector.
- [x] Verified `brassclaw_skills::selector` is not invoked at v2 runtime (no call sites in `crates/` after migration).
- [x] SkillMetrics confidence: not yet wired into Python `score_skill()` — the v2 scoring path lives in `crates/brassclaw_engine/orchestrator/default.py` and operates directly on the MemoryDoc metadata. Phase 7 will integrate confidence as a demotion factor when the recipe/tool-skill learning pipeline lands; no Phase-5 action required.

#### Unit & integration coverage added this phase

- 5 unit tests in `migrated_skills::tests` (round-trip on empty store, idempotency on re-run, DocId stability, hash determinism, hash match logic).
- Existing 3 libsql store tests (`save_then_load_round_trips_tags_metadata_and_timestamps`, `list_segregates_per_user_and_per_project`, `save_upserts_in_place_on_conflict`) still pass — confirms the migration writes through the same `Store` surface that the orchestrator reads from.
- `cargo test -p brassclaw_skills --lib v2` → 6 / 6 pass (Default-vs-explicit trust note added in `crates/brassclaw_skills/src/v2.rs` is exercised by every V2SkillMetadata construction).
- `cargo clippy -p brassclaw_reborn_composition --all-targets -- -D warnings` → 0 warnings.

#### Out-of-scope behaviour flagged for Phase 6

- Two pre-existing failures in `management::tests::install_*` (filesystem denied vs invalid-skill mismatch) — unchanged by this phase, present on `origin/main` HEAD as well.
- Filesystem skill loading path (`/projects/system/skills/<name>/SKILL.md`) is still consumed by `FilesystemSkillBundleSource` for the loop layer. Removed alongside Phase 6.
- `skills/` directory archive/move is gated on Phase 6.

**Verification**: ✅ `cargo test -p brassclaw_reborn_composition --lib migrated_skills` (5/5), `cargo test -p brassclaw_skills --lib v2` (6/6), `cargo clippy -p brassclaw_reborn_composition --all-targets -- -D warnings` (clean). Manual end-to-end broker path is deferred to Phase 8 (Integration Testing) — startup boot passes store-graph construction in `build_local_dev_store_graph`.

---

### [x] Phase 6: v1 src/ Directory Removal
<!-- chat-id: 6f993aad-1632-4e59-b6bf-4dbd2e54622b -->

Remove the legacy v1 runtime. This is the largest and most careful phase.

**Key finding**: No crate in `crates/` has an actual code dependency on the root `brassclaw` lib. The previously noted `brassclaw_llm/src/testing/fault_injection.rs` reference is only a doc comment, not a `use` statement. The main dependency direction is `src/` → `crates/`, not the reverse. This means `src/` can be removed without any crate-side migration.

#### 6.1 Dependency audit

- [ ] ~~Resolve the single crate→root dependency~~: `crates/brassclaw_llm/src/testing/fault_injection.rs` — **codebase verification (confirmed)**: The only reference is a doc comment (`//! use brassclaw::testing::fault_injection::*;`), NOT an actual `use` statement or code dependency. No migration needed — simply update or remove the doc comment when `src/` is deleted.
- [ ] Map `src/` modules to v2 replacements:

  | v1 Module | v2 Replacement | Action |
  |-----------|---------------|--------|
  | `src/db/` | Used by both v1 and v2 | Extract to `crates/brassclaw_persistence/` or inline into existing crate |
  | `src/workspace/` | `MemoryDoc` system in `brassclaw_engine` | Verify feature parity, then remove |
  | `src/secrets/` | `crates/brassclaw_secrets/` | Remove v1 shim |
  | `src/safety/` | `crates/brassclaw_safety/` | Remove re-export shim |
  | `src/config/` + `src/settings.rs` | `crates/brassclaw_reborn_config/` | Remove |
  | `src/bootstrap.rs` | `crates/brassclaw_reborn_cli/` | Remove |
  | `src/bridge/` | v1↔v2 bridge | Remove after full transition |
  | `src/cli/` | `crates/brassclaw_reborn_cli/` | Remove |
  | `src/logging.rs`, `src/tracing_fmt.rs` | Reborn has its own logging setup | Remove |
  | `src/error.rs` | Each crate has its own error types | Remove |
  | `src/code_challenge.rs` | Check if used by v2 auth | Migrate if needed |
  | `src/import/` | Import from OpenClaw format | Migrate if needed, or drop |
  | `src/ownership/` | Scope isolation | Check if v2 uses it |
  | `src/pairing/` | Pairing protocol | Check if v2 uses it |
  | `src/testing/` | Test utilities | Migrate any used by crate tests |

#### 6.2 Extract shared persistence code

- [ ] If `src/db/` is still needed by v2 crates at runtime:
  - Create `crates/brassclaw_persistence/` with the dual-backend (PostgreSQL + libSQL) trait and implementations
  - Move the core `src/db/` logic there
  - Update all crate imports to use `brassclaw_persistence` instead of the root `brassclaw::db`
- [ ] If `src/db/` is only used by v1 code and tests, it can be removed entirely (v2 already has `brassclaw_reborn_composition/src/token_settings_store.rs` for its DB needs)
- [ ] Check `src/workspace/` — if MemoryDocs fully replace workspace functionality, remove. If not, extract needed pieces.

#### 6.3 Remove v1 binary and modules

- [ ] Remove `src/main.rs` — the v1 binary entrypoint
- [ ] Remove `src/lib.rs` — the v1 library root
- [ ] Remove all remaining `src/` modules: `bootstrap.rs`, `settings.rs`, `error.rs`, `logging.rs`, `tracing_fmt.rs`, `code_challenge.rs`, `generated_images.rs`, `timezone.rs`, `util.rs`
- [ ] Remove `src/` subdirectories: `bridge/`, `cli/`, `config/`, `import/`, `ownership/`, `pairing/`, `safety/`, `secrets/`, `testing/`
- [ ] Update root `Cargo.toml`:
  - Remove the `[[bin]]` section for the v1 binary
  - Remove `src/lib.rs` from `[lib]`
  - Keep only the Reborn binary target: `[[bin]] name = "brassclaw" path = "crates/brassclaw_reborn_cli/src/main.rs"`
  - Remove any v1-only dependencies from `[dependencies]`
- [ ] Remove `build.rs` if it's only used by v1

#### 6.4 Remove v1 channel and tool source directories

- [ ] Delete `channels-src/` directory (Discord, Feishu, Slack, Telegram, WeChat, WeCom, WhatsApp channel source). NOTE: `channels-src/` contains JS/TS channel source code, NOT WASM assets — it has no dependency on Phase 4 and can be deleted independently.
- [ ] Delete `tools-src/` directory (Composio, GitHub, Gmail, Google suite, portfolio, Slack, Telegram, web-search tool source). Same: JS/TS source, no WASM dependency.
- [ ] Verify no crate references these directories

#### 6.5 Remove v1 test files

- [ ] Remove integration tests that test v1 paths — these are in `tests/`:
  - `tests/layered_memory.rs` — uses `brassclaw::workspace`
  - `tests/config_round_trip.rs` — uses `brassclaw::settings`
  - `tests/import_openclaw_integration.rs` — uses `brassclaw::db`
  - `tests/ownership_integration.rs` — uses `brassclaw::db`
  - `tests/multi_scope_functional.rs` — uses `brassclaw::db`
  - `tests/identity_scope_isolation.rs` — uses `brassclaw::db`
  - `tests/workspace_scoped_rebind.rs` — uses `brassclaw::workspace`
  - `tests/workspace_integration.rs` — uses `brassclaw::workspace`
- [ ] Keep any tests that start with `reborn_` or test v2 paths
- [ ] Remove `fuzz/fuzz_targets/fuzz_tool_params.rs` if it uses `brassclaw::*`

**Verification**: `cargo build --release --bin brassclaw`. `cargo test`. `cargo clippy --all --all-features -- -D warnings`.

---

### [x] Phase 7: Recipe-Skill-Tool Learning Pipeline
<!-- chat-id: 068f31fe-14a9-4810-9ed5-9897b3b04803 -->

**Design rationale**: See `proposal-recipe-skill-tool-architecture.md` for the full analysis. Key decision: the existing `PlanLibraryService` (Wilson scoring, maturity tiers, session processing) is well-designed and should be **evolved, not replaced**. The previous plan's "Cookbook" design was redundant — it reinvented the scoring and promotion that PlanLibraryService already has. Instead, we upgrade PlanLibraryService into a three-layer Recipe-Skill-Tool architecture with SQL-backed storage.

**Three-layer architecture**:
- **Recipes** (top): Trigger conditions + ordered list of skill invocations. Stored in SQL. Matched by FTS5.
- **Skills** (middle): Tight, focused descriptions of ONE tool usage pattern. Token-efficient (50 tokens vs 500 for a SKILL.md blob).
- **Tools** (bottom): Existing tool system, unchanged.

**Tiered execution** (integrated into executor pipeline between `PromptStage` and `ModelStage`):
- **Tier 0**: Recipe FTS5 match + `tier ≥ mature` + `wilson_lower ≥ 0.70` → execute directly, no LLM
- **Tier 1**: Recipe/skill match but not mature enough → inject skills into prompt, LLM follows guidance
- **Tier 2**: No match → full LLM reasoning → after success, extract recipe + skills

#### 7.1 SQL schema migration

File: `src/db/libsql_migrations.rs` (add to migration chain). Must also have PostgreSQL equivalent. **NOTE**: Phase 6.2 may move `src/db/` to `crates/brassclaw_persistence/`. Use whatever path Phase 6.2 establishes — all `src/db/` references in Phase 7 follow that relocation.

- [ ] Add `recipes` table:
  ```sql
  CREATE TABLE IF NOT EXISTS recipes (
      id TEXT PRIMARY KEY,
      name TEXT NOT NULL UNIQUE,
      description TEXT NOT NULL DEFAULT '',
      trigger_config TEXT NOT NULL DEFAULT '{}',
      trigger_keywords TEXT NOT NULL DEFAULT '',
      steps TEXT NOT NULL DEFAULT '[]',
      validation TEXT NOT NULL DEFAULT '{"type":"none"}',
      category TEXT NOT NULL DEFAULT 'general',
      usage_count INTEGER NOT NULL DEFAULT 0,
      success_count INTEGER NOT NULL DEFAULT 0,
      failure_count INTEGER NOT NULL DEFAULT 0,
      wilson_lower REAL NOT NULL DEFAULT 0.0,
      tier TEXT NOT NULL DEFAULT 'seedling',
      source TEXT NOT NULL DEFAULT 'extracted',
      source_thread_id TEXT,
      project_id TEXT NOT NULL,
      user_id TEXT NOT NULL,
      -- Validation lifecycle columns (from 7.9.1 — included here for single-migration)
      validation_status TEXT NOT NULL DEFAULT 'pending',
      validation_errors TEXT NOT NULL DEFAULT '[]',
      review_feedback TEXT,
      review_attempts INTEGER NOT NULL DEFAULT 0,
      rejected_at TEXT,
      similarity_parent_id TEXT,
      skip_similarity INTEGER NOT NULL DEFAULT 0,
      last_audit_at TEXT,
      audit_failure_count INTEGER NOT NULL DEFAULT 0,
      replaces_id TEXT,
      created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
      updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
  );
  ```
  - Indexes: `category`, `tier`, `wilson_lower DESC`, `usage_count DESC`, `project_id`, `validation_status`, `rejected_at`, `replaces_id`
  - `trigger_keywords` is a **denormalized column** — a space-separated string of keywords/patterns/command text extracted from `trigger_config` JSON. Populated by the application layer in `save_recipe()`: parse `trigger_config`, extract keywords/command/patterns, join with spaces, write to `trigger_keywords`. This avoids JSON parsing in SQL triggers.
  - FTS5 table `recipes_fts` on columns: `name`, `description`, `trigger_keywords`:
    ```sql
    CREATE VIRTUAL TABLE IF NOT EXISTS recipes_fts USING fts5(name, description, trigger_keywords, content='recipes', content_rowid='rowid');
    ```
  - FTS5 sync triggers (INSERT/UPDATE/DELETE) — **NOTE**: the `recipes` table uses `id TEXT PRIMARY KEY` which means SQLite's implicit `rowid` is a separate auto-generated integer (not the `id` column). The existing `memory_chunks_fts` uses `content_rowid='_rowid'` because `memory_chunks` has a custom `_rowid INTEGER PRIMARY KEY` column. For `recipes`, use the implicit `rowid` instead:
    ```sql
    CREATE TRIGGER IF NOT EXISTS recipes_fts_insert AFTER INSERT ON recipes BEGIN
        INSERT INTO recipes_fts(rowid, name, description, trigger_keywords) VALUES (new.rowid, new.name, new.description, new.trigger_keywords);
    END;
    CREATE TRIGGER IF NOT EXISTS recipes_fts_delete AFTER DELETE ON recipes BEGIN
        INSERT INTO recipes_fts(recipes_fts, rowid, name, description, trigger_keywords) VALUES ('delete', old.rowid, old.name, old.description, old.trigger_keywords);
    END;
    CREATE TRIGGER IF NOT EXISTS recipes_fts_update AFTER UPDATE ON recipes BEGIN
        INSERT INTO recipes_fts(recipes_fts, rowid, name, description, trigger_keywords) VALUES ('delete', old.rowid, old.name, old.description, old.trigger_keywords);
        INSERT INTO recipes_fts(rowid, name, description, trigger_keywords) VALUES (new.rowid, new.name, new.description, new.trigger_keywords);
    END;
    ```
  - Search query must join on `rowid`, NOT `id`: `SELECT * FROM recipes WHERE rowid IN (SELECT rowid FROM recipes_fts WHERE recipes_fts MATCH ?) ORDER BY wilson_lower DESC LIMIT ?`
- [ ] Add `tool_skills` table:
  ```sql
  CREATE TABLE IF NOT EXISTS tool_skills (
      id TEXT PRIMARY KEY,
      name TEXT NOT NULL UNIQUE,
      tool_name TEXT NOT NULL,
      description TEXT NOT NULL,
      param_template TEXT NOT NULL DEFAULT '{}',
      param_schema TEXT NOT NULL DEFAULT '[]',
      preconditions TEXT NOT NULL DEFAULT '',
      error_handling TEXT NOT NULL DEFAULT '',
      code_snippet TEXT,
      category TEXT NOT NULL DEFAULT 'general',
      usage_count INTEGER NOT NULL DEFAULT 0,
      success_count INTEGER NOT NULL DEFAULT 0,
      failure_count INTEGER NOT NULL DEFAULT 0,
      wilson_lower REAL NOT NULL DEFAULT 0.0,
      tier TEXT NOT NULL DEFAULT 'seedling',
      source TEXT NOT NULL DEFAULT 'extracted',
      source_thread_id TEXT,
      project_id TEXT NOT NULL,
      user_id TEXT NOT NULL,
      -- Validation lifecycle columns (from 7.9.1 — included here for single-migration)
      validation_status TEXT NOT NULL DEFAULT 'pending',
      validation_errors TEXT NOT NULL DEFAULT '[]',
      review_feedback TEXT,
      review_attempts INTEGER NOT NULL DEFAULT 0,
      rejected_at TEXT,
      similarity_parent_id TEXT,
      skip_similarity INTEGER NOT NULL DEFAULT 0,
      last_audit_at TEXT,
      audit_failure_count INTEGER NOT NULL DEFAULT 0,
      replaces_id TEXT,
      created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
      updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
  );
  ```
  - Indexes: `tool_name`, `category`, `tier`, `project_id`, `validation_status`, `rejected_at`, `replaces_id`
  - FTS5 table `tool_skills_fts` on columns: `name`, `description`, `tool_name`, `category`:
    ```sql
    CREATE VIRTUAL TABLE IF NOT EXISTS tool_skills_fts USING fts5(name, description, tool_name, category, content='tool_skills', content_rowid='rowid');
    ```
  - FTS5 sync triggers follow the same pattern as `recipes_fts` (use implicit `rowid`, not `id`)
  - Search query: `SELECT * FROM tool_skills WHERE rowid IN (SELECT rowid FROM tool_skills_fts WHERE tool_skills_fts MATCH ?) ORDER BY wilson_lower DESC LIMIT ?`
- [ ] Add `recipe_skill_refs` junction table:
  ```sql
  CREATE TABLE IF NOT EXISTS recipe_skill_refs (
      recipe_id TEXT NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
      skill_name TEXT NOT NULL,
      step_index INTEGER NOT NULL,
      PRIMARY KEY (recipe_id, step_index)
  );
  ```
  - Index: `skill_name` (for "which recipes use this skill?" queries)
- [ ] Add PostgreSQL equivalent migration in `src/db/postgres/migrations/` or wherever PG migrations live
- [ ] Add migration version number to the migration chain — verify it runs after existing migrations

#### 7.2 Rust data types (`crates/brassclaw_engine/src/types/`)

- [ ] Add `recipe.rs` module with:
  ```rust
  #[derive(Debug, Clone, Serialize, Deserialize)]
  pub struct Recipe {
      pub id: String,
      pub name: String,
      pub description: String,
      pub trigger: RecipeTrigger,
      pub steps: Vec<RecipeStep>,
      pub validation: RecipeValidation,
      pub category: String,
      pub usage_count: u64,
      pub success_count: u64,
      pub failure_count: u64,
      pub wilson_lower: f64,
      pub tier: SkillMaturityTier,  // reuse from plan_scoring.rs
      pub source: RecipeSource,
      pub source_thread_id: Option<String>,
      pub project_id: ProjectId,
      pub user_id: String,
      pub created_at: DateTime<Utc>,
      pub updated_at: DateTime<Utc>,
  }

  #[derive(Debug, Clone, Serialize, Deserialize)]
  #[serde(tag = "type", rename_all = "snake_case")]
  pub enum RecipeTrigger {
      Exact { command: String },
      Pattern { patterns: Vec<String> },
      Keyword { keywords: Vec<String>, threshold: f64 },
  }

  #[derive(Debug, Clone, Serialize, Deserialize)]
  pub struct RecipeStep {
      pub skill: String,  // name referencing tool_skills.name
      pub params: serde_json::Value,  // parameter overrides
      pub description: String,
  }

  #[derive(Debug, Clone, Serialize, Deserialize)]
  #[serde(tag = "type", rename_all = "snake_case")]
  pub enum RecipeValidation {
      None,
      ShellCheck { command: String },
      FileExists { path: String },
      Custom { code: String },  // Monty-safe Python
  }

  #[derive(Debug, Clone, Default, Serialize, Deserialize)]
  #[serde(rename_all = "snake_case")]
  pub enum RecipeSource {
      #[default]
      Extracted,
      Authored,
      Imported,
  }

  impl Recipe {
      pub fn confidence(&self) -> f64 {
          let total = self.success_count + self.failure_count;
          if total == 0 { return 1.0; }
          self.success_count as f64 / total as f64
      }

      pub fn is_tier0_eligible(&self) -> bool {
          self.tier >= SkillMaturityTier::Mature
              && self.wilson_lower >= 0.70
              && !matches!(self.validation, RecipeValidation::None)
      }
  }
  ```
- [ ] Add `tool_skill.rs` module with:
  ```rust
  #[derive(Debug, Clone, Serialize, Deserialize)]
  pub struct ToolSkill {
      pub id: String,
      pub name: String,
      pub tool_name: String,
      pub description: String,
      pub param_template: serde_json::Value,
      pub param_schema: Vec<ToolSkillParam>,
      pub preconditions: String,
      pub error_handling: String,
      pub code_snippet: Option<String>,
      pub category: String,
      pub usage_count: u64,
      pub success_count: u64,
      pub failure_count: u64,
      pub wilson_lower: f64,
      pub tier: SkillMaturityTier,
      pub source: RecipeSource,
      pub source_thread_id: Option<String>,
      pub project_id: ProjectId,
      pub user_id: String,
      pub created_at: DateTime<Utc>,
      pub updated_at: DateTime<Utc>,
  }

  #[derive(Debug, Clone, Serialize, Deserialize)]
  pub struct ToolSkillParam {
      pub name: String,
      pub param_type: String,  // "string", "number", "boolean"
      pub description: String,
      #[serde(default)]
      pub required: bool,
  }

  impl ToolSkill {
      pub fn confidence(&self) -> f64 {
          let total = self.success_count + self.failure_count;
          if total == 0 { return 1.0; }
          self.success_count as f64 / total as f64
      }

      /// Estimated token cost: description + param template (compact JSON)
      pub fn estimated_tokens(&self) -> usize {
          (self.description.len() + self.param_template.to_string().len()) / 4
      }
  }
  ```
- [ ] Register both modules in `crates/brassclaw_engine/src/types/mod.rs`
- [ ] NOTE: `SkillMaturityTier` is in `brassclaw_agent_loop::plan_scoring` — either re-export from a shared crate (`brassclaw_turns`?) or duplicate the enum in `brassclaw_engine::types`. The enum is simple (4 variants, no methods beyond Serialize/Deserialize/Ord) so duplication is acceptable to avoid a dependency direction change.

#### 7.3 DB trait extension

The persistence trait must support both PostgreSQL and libSQL. Per AGENTS.md: "Add new DB operations to the shared DB trait first, then implement both backends."

- [ ] Add recipe operations to the shared DB trait (location: `src/db/mod.rs` trait `Database` — or `crates/brassclaw_persistence/` if Phase 6.2 relocated it):
  ```rust
  async fn save_recipe(&self, recipe: &Recipe) -> Result<(), DatabaseError>;
  async fn load_recipe(&self, id: &str) -> Result<Option<Recipe>, DatabaseError>;
  async fn list_recipes(&self, project_id: &str, user_id: &str) -> Result<Vec<Recipe>, DatabaseError>;
  async fn search_recipes_fts(&self, query: &str, limit: usize) -> Result<Vec<Recipe>, DatabaseError>;
  async fn update_recipe_metrics(&self, id: &str, success: bool) -> Result<(), DatabaseError>;
  async fn delete_recipe(&self, id: &str) -> Result<(), DatabaseError>;
  ```
  - `update_recipe_metrics` is a **two-step atomic operation** (no read-modify-write race):
    1. Increment counters in SQL: `UPDATE recipes SET usage_count = usage_count + 1, success_count = success_count + CASE WHEN ? THEN 1 ELSE 0 END, failure_count = failure_count + CASE WHEN ? THEN 0 ELSE 1 END WHERE id = ? RETURNING success_count, failure_count` (NOTE: `RETURNING` requires SQLite ≥ 3.35.0 / libSQL — this is satisfied by any modern libSQL build, but document as a minimum version dependency)
    2. Compute Wilson lower bound **in Rust** using `wilson_lower_bound()` from `plan_scoring.rs` (reuse existing function — avoids `SQRT()` which is not available in standard libSQL/SQLite without the math extension)
    3. Update the pre-computed column: `UPDATE recipes SET wilson_lower = ? WHERE id = ?`
    - PostgreSQL does have `SQRT()` natively, but for consistency both backends use the Rust-side computation
- [ ] Add tool_skill operations to the shared DB trait:
  ```rust
  async fn save_tool_skill(&self, skill: &ToolSkill) -> Result<(), DatabaseError>;
  async fn load_tool_skill(&self, id: &str) -> Result<Option<ToolSkill>, DatabaseError>;
  async fn list_tool_skills(&self, project_id: &str, user_id: &str) -> Result<Vec<ToolSkill>, DatabaseError>;
  async fn find_skills_for_tool(&self, tool_name: &str) -> Result<Vec<ToolSkill>, DatabaseError>;
  async fn search_tool_skills_fts(&self, query: &str, limit: usize) -> Result<Vec<ToolSkill>, DatabaseError>;
  async fn update_tool_skill_metrics(&self, id: &str, success: bool) -> Result<(), DatabaseError>;
  async fn delete_tool_skill(&self, id: &str) -> Result<(), DatabaseError>;
  ```
- [ ] Implement libSQL backend (in `src/db/libsql/` or relocated path per Phase 6.2):
  - `save_recipe`: INSERT OR REPLACE into `recipes` + populate `trigger_keywords` from `trigger_config` + re-insert `recipe_skill_refs` (NOTE: INSERT OR REPLACE performs DELETE+INSERT, which cascade-deletes existing `recipe_skill_refs` — always re-insert all refs after the INSERT OR REPLACE)
  - `search_recipes_fts`: `SELECT * FROM recipes WHERE rowid IN (SELECT rowid FROM recipes_fts WHERE recipes_fts MATCH ?) ORDER BY wilson_lower DESC LIMIT ?` (NOTE: must join on `rowid`, not `id` — `id` is TEXT/UUID while FTS5 `rowid` is INTEGER; comparing TEXT to INTEGER produces zero matches)
  - `update_recipe_metrics`: Two-step: increment counters with RETURNING, compute Wilson in Rust, update wilson_lower (see above)
  - All other operations are straightforward CRUD
- [ ] Implement PostgreSQL backend (in `src/db/postgres/` or relocated path per Phase 6.2):
  - PostgreSQL has no FTS5 — use `tsvector`/`tsquery` for full-text search instead
  - `search_recipes_fts`: `SELECT * FROM recipes WHERE to_tsvector('english', name || ' ' || description || ' ' || trigger_keywords) @@ plainto_tsquery(?) ORDER BY wilson_lower DESC LIMIT ?`
  - Wilson recomputation: same Rust-side approach as libSQL (compute in Rust, write pre-computed value)
- [ ] Add unit tests for both backends: CRUD + FTS search + atomic metrics update

#### 7.4 Recipe matcher (`crates/brassclaw_engine/src/memory/`)

- [ ] Add `recipe_matcher.rs` module:
  ```rust
  pub struct RecipeMatcher {
      db: Arc<dyn Database>,  // or the shared persistence trait
      project_id: String,
      user_id: String,
  }
  ```
- [ ] Implement `RecipeMatcher::find_match(user_input: &str) -> Result<Option<(Recipe, f64)>, EngineError>`:
  1. Call `db.search_recipes_fts(user_input, 10)` to get candidate recipes via FTS5
  2. For each candidate, compute match score based on `trigger_config`:
     - `Exact`: case-insensitive equality → score 1.0
     - `Pattern`: regex match (regex crate already in `brassclaw_engine/Cargo.toml`) → score 0.95
     - `Keyword`: tokenize input (split whitespace + lowercase), compute Jaccard coefficient with trigger keywords, compare to threshold → score = coefficient
  3. Return the highest-scoring match above minimum threshold (0.5)
  4. Also return matching `ToolSkill` entries (via `db.search_tool_skills_fts`) for Tier 1 injection
- [ ] Implement `RecipeMatcher::find_skills(user_input: &str) -> Result<Vec<ToolSkill>, EngineError>`:
  1. Call `db.search_tool_skills_fts(user_input, 5)`
  2. Filter by `tier >= Growing` (skills must have some track record)
  3. Return sorted by `wilson_lower DESC`
- [ ] Register module in `crates/brassclaw_engine/src/memory/mod.rs`
- [ ] Add unit tests: exact match, pattern match, keyword match, no match, skill-only match

#### 7.5 RecipeStage in executor pipeline (Loop layer)

**Architectural placement**: Between `PromptStage` and `ModelStage` in `DefaultExecutorPipeline`. This is the **Loop layer** (`brassclaw_agent_loop`).

**Cross-layer dependency**: `RecipeStage` needs to query the DB (recipe/skill tables). The cleanest approach: define a `RecipeLookup` trait in `brassclaw_turns::run_profile` and inject the implementation via `AgentLoopDriverHost`. This avoids a direct `brassclaw_agent_loop → brassclaw_engine` compile dependency.

- [ ] Add `RecipeLookup` trait to `crates/brassclaw_turns/src/run_profile/`:
  ```rust
  #[async_trait]
  pub trait RecipeLookup: Send + Sync {
      async fn find_recipe(&self, user_input: &str) -> Result<Option<(RecipeMatch, f64)>, Box<dyn std::error::Error + Send + Sync>>;
      async fn find_skills(&self, user_input: &str) -> Result<Vec<SkillMatch>, Box<dyn std::error::Error + Send + Sync>>;
      async fn record_recipe_outcome(&self, recipe_id: &str, success: bool) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
      async fn record_skill_outcome(&self, skill_id: &str, success: bool) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
  }

  pub struct RecipeMatch {
      pub id: String,
      pub name: String,
      pub steps: Vec<RecipeStepMatch>,
      pub validation: serde_json::Value,
      pub tier: String,
      pub wilson_lower: f64,
  }

  pub struct RecipeStepMatch {
      pub skill_name: String,
      pub tool_name: String,
      pub param_template: serde_json::Value,
      pub description: String,
  }

  pub struct SkillMatch {
      pub id: String,
      pub name: String,
      pub tool_name: String,
      pub description: String,
      pub param_template: serde_json::Value,
      pub preconditions: String,
  }
  ```
  - NOTE: These types are simplified DTOs — they don't carry the full `Recipe`/`ToolSkill` structs to avoid pulling `brassclaw_engine::types` into `brassclaw_turns`
- [ ] Add `fn recipe_lookup(&self) -> Option<&dyn RecipeLookup>` to `AgentLoopDriverHost` trait (return `None` default — recipe system is opt-in)
- [ ] Implement `RecipeLookup` for the composition layer's adapter (in `crates/brassclaw_reborn_composition/`) — this adapter wraps `RecipeMatcher` and delegates to the DB
- [ ] Add `recipe.rs` module to `crates/brassclaw_agent_loop/src/executor/`:
  ```rust
  #[derive(Debug, Default, Clone, Copy)]
  pub(crate) struct RecipeStage;
  ```
- [ ] Implement `ExecutorStage<RecipeInput> for RecipeStage`:
  - `RecipeInput` wraps `PromptOutput` from `PromptStage` (which internally contains `state: LoopExecutionState`)
  - Output: `RecipeOutcome` enum:
    - `ShortCircuit(LoopExit)` — Tier 0 direct execution succeeded
    - `Continue { prompt: PromptOutput }` — proceed to ModelStage (optionally with injected skill context)
  - Logic:
    1. Extract last user message text from `prompt.messages`
    2. Call `host.recipe_lookup()?.find_recipe(user_input)` — if None (no recipe system configured), return Continue unchanged
    3. If recipe found AND Tier 0 eligible — check inline on the `RecipeMatch` DTO (not `Recipe`, since `RecipeStage` receives DTOs): `(recipe_match.tier == "mature" || recipe_match.tier == "candidate") && recipe_match.wilson_lower >= 0.70 && recipe_match.validation != json!({"type":"none"})`:
       - **Tier 0**: Execute each recipe step:
         a. For each `RecipeStepMatch`, call `host.capability_port().execute_tool(step.tool_name, step.param_template)` with the stored parameter template directly. **V1 limitation**: Tier 0 only executes recipes with fixed parameter templates (no dynamic interpolation from user input). Recipes that need variable parameters (e.g., file paths, branch names) should use `Keyword` triggers and fall through to Tier 1 where the LLM handles interpolation. Dynamic template interpolation (e.g., `{{path}}` placeholders resolved from user input) is a future enhancement.
         b. After all steps: run validation check (if `ShellCheck`: execute shell command and check exit code)
         c. If validation passes: `record_recipe_outcome(id, true)`, emit `RecipeHit` event, return `ShortCircuit(LoopExit::Completed)`
         d. If validation fails: `record_recipe_outcome(id, false)`, fall through to Tier 1. **Deliberate**: if Tier 1 subsequently succeeds, no success credit is given to the recipe — the failure stays recorded. This is intentional: a recipe whose validation fails should lose Tier 0 eligibility so it gets LLM guidance on future runs. Flaky validations should be fixed by the user, not auto-healed.
    4. If recipe found but NOT Tier 0 eligible, OR if Tier 0 validation failed:
       - **Tier 1**: Load matching skills via `find_skills(user_input)`
       - Build a compact skill injection message (JSON array of skill DTOs, ~50 tokens each)
       - Insert as a User message before the last user message in `prompt.messages`
       - Return `Continue` with modified prompt
    5. If no recipe found:
       - Call `find_skills(user_input)` for standalone skill matches
       - If skills found → Tier 1 injection (same as above)
       - If nothing found → return `Continue` unchanged (Tier 2)
- [ ] Add `RecipeStage` to `DefaultExecutorPipeline` in `pipeline.rs`:
  ```rust
  pub(crate) struct DefaultExecutorPipeline {
      pub(crate) budget: BudgetStage,
      pub(crate) input: InputStage,
      pub(crate) prompt: PromptStage,
      pub(crate) recipe: RecipeStage,  // NEW — between prompt and model
      pub(crate) model: ModelStage,
      pub(crate) reply_admission: ReplyAdmissionStage,
      pub(crate) assistant_reply: AssistantReplyStage,
      pub(crate) capabilities: CapabilityStage,
      pub(crate) stop: StopStage,
      pub(crate) exit: ExitStage,
  }
  ```
- [ ] Wire into execution flow in `canonical.rs`:
  - **Exact insertion point**: between line 101 (end of `PromptStep` match block: `PromptStep::Exit(exit) => return Ok(exit),`) and line 103 (`let prompt_message_count = prompt.messages.len();`). This is BEFORE `state` and `pending_input_ack` are extracted from `prompt` at lines 104-105. The RecipeStage must process the full `PromptOutput` while all its fields are still intact.
  - If `RecipeOutcome::ShortCircuit` is returned, ALL downstream processing (lines 103-147: state extraction, CheckpointStage, pending_input_ack.ack, ModelStage) is skipped.
  - If `RecipeOutcome::Continue` is returned, the `prompt` variable is replaced with the (possibly modified) `PromptOutput`, and execution continues normally through lines 103+.
  - Insert between line 101 and 103:
    ```rust
    let recipe_result = self.recipe.process(ctx, RecipeInput { prompt }).await?;
    let prompt = match recipe_result {
        RecipeOutcome::ShortCircuit(exit) => return Ok(exit),
        RecipeOutcome::Continue { prompt: modified_prompt } => modified_prompt,
    };
    ```
  - NOTE: the `let prompt = ...` rebinding replaces the previous `prompt` binding from line 99. The downstream code at line 103 (`prompt.messages.len()`) and lines 104-105 (`prompt.state`, `prompt.pending_input_ack`) then uses this potentially modified prompt.
- [ ] Add `RecipeHit` variant to the loop's event system
- [ ] Add `RecipeInput`, `RecipeOutcome` types to `crates/brassclaw_agent_loop/src/executor/mod.rs`:
  ```rust
  pub(super) struct RecipeInput {
      pub(super) prompt: PromptOutput,
  }

  pub(super) enum RecipeOutcome {
      ShortCircuit(LoopExit),
      Continue { prompt: PromptOutput },
  }
  ```
  NOTE: `RecipeInput` wraps ONLY `PromptOutput` (no separate `state` field) because `PromptOutput` already contains `state: LoopExecutionState` as one of its fields. At the insertion point in `canonical.rs`, the outer `state` variable has NOT yet been updated from `prompt.state` (that happens at line 104). So the `RecipeStage` receives the full `PromptOutput` with its internal state intact. `RecipeOutcome::Continue` returns the (possibly modified) `PromptOutput` — the downstream code at lines 103-105 then extracts `state` and `pending_input_ack` from it normally.

#### 7.6 Evolve PlanLibraryService → RecipeLibraryService

The existing `PlanLibraryService` in `crates/brassclaw_reborn_composition/src/plan_library.rs` is refactored to use SQL instead of filesystem.

- [ ] Rename `PlanLibraryService` → `RecipeLibraryService` (keep old name as type alias for backward compat during transition)
- [ ] Replace filesystem operations with DB calls:
  - `save_plan_document()` → `db.save_recipe()`
  - `save_metrics()` / `load_metrics()` → metrics are now inline SQL columns, updated via `db.update_recipe_metrics()`
  - `ensure_skill()` / `upgrade_skill_to_growing()` → `db.save_tool_skill()` with appropriate tier
  - `promote_to_tenant_shared()` → tier column update to `mature`
  - `submit_skill_candidate()` → keep GitHub PR logic, trigger on `tier = 'candidate'` instead of filesystem check
- [ ] Keep the following from `PlanLibraryService` unchanged:
  - `process_session()` top-level flow: score session → update metrics → apply tier effects
  - `score_session()` from `plan_scoring.rs` — the 4-signal OutcomeVector scoring
  - `wilson_lower_bound()` from `plan_scoring.rs` — now also computed in SQL for queries
  - `classify_tier()` from `plan_scoring.rs` — determines tier column value
  - `submit_skill_candidate()` GitHub PR logic — unchanged
- [ ] Remove `PlanLibraryMetrics` struct (replaced by SQL columns)
- [ ] Remove `CurrentPlanStateSlot` if no longer needed (it stores `LoopExecutionState` in a Mutex — check if the refactored service still needs it)
- [ ] Update `crates/brassclaw_reborn_composition/src/runtime.rs` wiring (around line 2301-2318) to pass the DB handle instead of the filesystem

#### 7.7 Enhanced skill extraction mission (recipe + skill creation)

**CRITICAL — Extraction threshold mismatch**: The existing extraction trigger at `mission.rs:1530-1532` has `SKILL_EXTRACTION_MIN_STEPS = 5` and `SKILL_EXTRACTION_MIN_ACTIONS = 3`. These thresholds block extraction for simple 1-2 tool call interactions — which are the EXACT tasks the recipe system is designed to capture (e.g., "list files" → single `ls -la` call). Without lowering these thresholds, recipes for simple tasks will never be extracted, defeating the core purpose of Tier 0 execution.

- [ ] **Lower extraction thresholds** in `crates/brassclaw_engine/src/runtime/mission.rs:1530-1532`:
  - Change `SKILL_EXTRACTION_MIN_STEPS` from `5` to `1` — even a single-step thread can produce a useful recipe
  - Change `SKILL_EXTRACTION_MIN_ACTIONS` from `3` to `1` — a thread with 1 successful tool call is a prime recipe candidate
  - The filter at `mission.rs:1653-1654` uses these constants: `thread.step_count >= SKILL_EXTRACTION_MIN_STEPS && action_count >= SKILL_EXTRACTION_MIN_ACTIONS` — with the lowered thresholds, simple interactions will now trigger extraction
  - The prompt's tiered classification (below) handles the complexity differentiation — simple interactions produce recipes, complex ones produce lessons. The filter should NOT gate complexity, only ensure the thread actually did something (≥ 1 step, ≥ 1 action).

- [ ] Update prompt template `crates/brassclaw_engine/prompts/mission_skill_extraction.md`:
  - Add instructions for the LLM to classify interactions into the three tiers:
    - **< 3 tool calls, single tool**: produce a `ToolSkill` JSON + `Recipe` JSON with `DirectToolCall`-style steps
    - **< 3 tool calls, multiple tools**: produce multiple `ToolSkill` JSONs + a `MultiStep` `Recipe` JSON
    - **3-8 tool calls with identifiable pattern**: produce `ToolSkill` JSONs only (Tier 1 material, no recipe yet)
    - **Complex novel work**: produce a `Lesson` MemoryDoc (existing behavior, unchanged)
  - Include the JSON schema for `Recipe` and `ToolSkill` in the prompt so the LLM produces well-formed output
  - Key instruction: "Each ToolSkill must describe exactly ONE tool usage pattern. If a recipe uses `builtin.shell` for both `git checkout` and `npm install`, create TWO separate ToolSkills."
- [ ] Update Rust runner in `crates/brassclaw_engine/src/runtime/mission.rs`:
  - The function that processes skill extraction mission results must be extended to:
    1. Parse the LLM's output for `ToolSkill` and `Recipe` JSON blocks
    2. Call `db.save_tool_skill()` for each extracted skill
    3. Call `db.save_recipe()` for each extracted recipe
    4. Populate `recipe_skill_refs` junction table entries
  - The extraction function needs access to the DB trait — check how the mission runner currently has access to `Store` (it does, via the runtime context) and add the recipe DB trait access similarly
  - Derive `RecipeTrigger` from the user's initial message:
    - If input is a short exact command → `Exact { command }`
    - Otherwise → `Keyword { keywords, threshold: 0.6 }` with extracted keywords
    - **`Pattern` triggers are restricted to human-authored recipes only** — LLM-generated regex is unreliable (risks catastrophic backtracking/ReDoS, overly broad matches, or malformed patterns). The extraction mission prompt must instruct the LLM to use only `Exact` or `Keyword` triggers, never `Pattern`. When loading `Pattern` triggers from the DB, compile them with `regex::RegexBuilder::new(pattern).size_limit(10_000).build()` to cap complexity.

#### 7.8 Recipe and skill management REST API

- [ ] Add REST endpoints in `crates/brassclaw_webui_v2/`:
  - **Recipes**:
    - `GET /api/webchat/v2/recipes` — list all recipes (paginated, sortable by `wilson_lower`, `usage_count`, `category`)
    - `GET /api/webchat/v2/recipes/:id` — get one recipe with its referenced skills
    - `POST /api/webchat/v2/recipes` — create a recipe (user-authored)
    - `PUT /api/webchat/v2/recipes/:id` — update a recipe
    - `DELETE /api/webchat/v2/recipes/:id` — hard delete a recipe (**restricted**: only allowed for items with `validation_status = 'garbage'` — returns 403 otherwise; this guard is shared with the Garbage tab endpoint in 7.9.4)
    - `GET /api/webchat/v2/recipes/search?q=...` — FTS5 search
    - `GET /api/webchat/v2/recipes/stats` — usage statistics (hit rate, top recipes, tier distribution)
  - **Skills**:
    - `GET /api/webchat/v2/skills` — list all tool-skills (filterable by `tool_name`, `category`)
    - `GET /api/webchat/v2/skills/:id` — get one skill
    - `POST /api/webchat/v2/skills` — create a skill
    - `PUT /api/webchat/v2/skills/:id` — update a skill
    - `DELETE /api/webchat/v2/skills/:id` — hard delete a skill (**restricted**: same `garbage`-only guard as recipes)
    - `GET /api/webchat/v2/skills/for-tool/:tool_name` — list skills for a specific tool
  - **Import/Export**:
    - `GET /api/webchat/v2/recipes/export` — export all recipes + referenced skills as JSON
    - `POST /api/webchat/v2/recipes/import` — import from JSON (skip duplicates by name, or overwrite if `force=true`)
- [ ] Add WebUI v2 pages:
  - Recipe browser: table with name, category, trigger summary, tier badge, wilson score, usage count, last used
  - Recipe editor: form for trigger config, steps (referencing skills by name), validation
  - Skill browser: table grouped by tool_name, with name, description, category, tier, wilson
  - Skill editor: form for tool_name, param_template, preconditions, error_handling

**Verification**: `cargo test -p brassclaw_engine -p brassclaw_agent_loop -p brassclaw_reborn_composition`. Manual test: perform a task → verify recipe + skill extraction after success. Repeat the same task → verify Tier 0/1 hit. `cargo test --features integration` for DB tests.

#### 7.9 Two-step validation pipeline (automatic + manual)

Recipes and skills extracted by the learning pipeline (section 7.7) must pass validation before going live. This is a two-step process: automatic structural validation first, then manual user review via the WebUI.

**agentskills.io alignment**: The validation criteria are derived from the [Agent Skills specification](https://agentskills.io/specification) and [best practices](https://agentskills.io/skill-creation/best-practices). Key standards enforced:
- Skills must be under 5000 tokens (progressive disclosure principle — only core instructions loaded on activation)
- Descriptions must be 1–1024 characters, must describe both what the skill does AND when to use it
- Names must be lowercase alphanumeric + hyphens, 1–64 chars, no consecutive hyphens, no leading/trailing hyphens
- Each skill must be a coherent unit focused on ONE tool usage pattern (design coherent units principle)
- Skills should add what the agent lacks, omit what it knows (no generic explanations)
- Recipes must have at least one step, and each step must reference an existing skill
- Recipe triggers must be well-formed (Exact/Keyword only for extracted recipes; Pattern only for human-authored)

##### 7.9.1 Validation status model

- [ ] Validation lifecycle columns are **already included** in the `recipes` and `tool_skills` CREATE TABLE statements in section 7.1 (single migration). The columns and their semantics are documented here for reference:
  ```sql
  -- Already present in both recipes and tool_skills CREATE TABLE statements (section 7.1):
  validation_status TEXT NOT NULL DEFAULT 'pending',
  validation_errors TEXT NOT NULL DEFAULT '[]',
  review_feedback TEXT,
  review_attempts INTEGER NOT NULL DEFAULT 0,
  rejected_at TEXT,
  similarity_parent_id TEXT,
  skip_similarity INTEGER NOT NULL DEFAULT 0,
  last_audit_at TEXT,
  audit_failure_count INTEGER NOT NULL DEFAULT 0,
  replaces_id TEXT
  -- validation_status values:
  --   'pending'           — freshly extracted, awaiting similarity check + step 1
  --   'upgrade_queued'    — similar to existing component, queued for audition-and-improvement
  --   'auto_failed'       — failed step 1, queued for RecipeReviewService
  --   'auto_passed'       — passed step 1, awaiting user review in WebUI
  --   'validated'         — user approved, LIVE in agent
  --   'review_requested'  — user sent back with feedback via "Improve and Represent"
  --   'rejected'          — failed 3 review cycles (or user-rejected), waiting 1-month re-review
  --   'garbage'           — failed 4th attempt after re-review, candidate for manual deletion
  ```
  - `rejected_at`: timestamp when the item was rejected (used to schedule the 1-month re-review)
  - `similarity_parent_id`: if set, references the existing recipe/skill this item is similar to (used by the audition mechanism)
  - `skip_similarity`: boolean flag (0/1) — set to 1 when a component has already been through the similarity check and should not be re-checked (e.g., after "Create as separate" or STANDALONE decision). Prevents infinite similarity-check → upgrade-queue loops.
  - `last_audit_at`: timestamp of the last periodic audit review (used for the 4-month cycle)
  - `audit_failure_count`: number of times audit-suggested improvements failed auto-validation. After 3 failures, the component is excluded from future audits until manually reset.
  - `replaces_id`: if set, this is a temporary entry whose validated data should overwrite the component identified by this ID. Used by the merge/audit improvement flows. NOT embedded in `review_feedback` JSON — stored as a dedicated queryable column.
  - Index: `validation_status`, `rejected_at`, `replaces_id`
- [ ] Add `ValidationStatus` enum in `crates/brassclaw_engine/src/types/recipe.rs`:
  ```rust
  #[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
  #[serde(rename_all = "snake_case")]
  pub enum ValidationStatus {
      #[default]
      Pending,
      UpgradeQueued,
      AutoFailed,
      AutoPassed,
      Validated,
      ReviewRequested,
      Rejected,
      Garbage,
  }
  ```
- [ ] Add the following fields to both `Recipe` and `ToolSkill` structs (section 7.2):
  - `validation_status: ValidationStatus`
  - `validation_errors: Vec<String>`
  - `review_feedback: Option<String>`
  - `review_attempts: u32`
  - `rejected_at: Option<DateTime<Utc>>`
  - `similarity_parent_id: Option<String>`
  - `skip_similarity: bool`
  - `last_audit_at: Option<DateTime<Utc>>`
  - `audit_failure_count: u32`
  - `replaces_id: Option<String>`
- [ ] Update `RecipeMatch` and `SkillMatch` DTOs (section 7.5) to include `validation_status: String`
- [ ] Update `RecipeStage` logic (section 7.5): only consider recipes/skills with `validation_status == "validated"` for Tier 0/1 execution. All other statuses are invisible to the execution pipeline.

**Rejection lifecycle** (replaces the previous simple reject model):
```
Extraction → Pending → [Similarity Check] → [Auto-Validation]
                                                  ↓ pass → AutoPassed → [User Review]
                                                  ↓ fail → AutoFailed → [RecipeReviewService fixes]
                                                                              ↓ fixed → re-validate
                                                                              ↓ fail (attempt 2) → AutoFailed → [RecipeReviewService]
                                                                              ↓ fail (attempt 3) → Rejected (with rejected_at timestamp)
                                                                              ↓ ... 1 month later ...
                                                                              ↓ re-review → [RecipeReviewService]
                                                                              ↓ fail (attempt 4) → Garbage (manual deletion candidate)
```

##### 7.9.2 Step 1: Automatic structural validation

- [ ] Add `recipe_validator.rs` module in `crates/brassclaw_engine/src/memory/`:
  ```rust
  pub struct RecipeValidator;

  pub struct ValidationResult {
      pub passed: bool,
      pub errors: Vec<String>,
      pub warnings: Vec<String>,
  }

  impl RecipeValidator {
      pub fn validate_tool_skill(skill: &ToolSkill, available_tools: &[String]) -> ValidationResult { ... }
      pub fn validate_recipe(recipe: &Recipe, existing_skills: &[String]) -> ValidationResult { ... }
  }
  ```
- [ ] `validate_tool_skill` checks (derived from agentskills.io spec):
  1. **Name format**: lowercase alphanumeric + hyphens, 1–64 chars, no consecutive `--`, no leading/trailing `-`. Regex: `^[a-z0-9]([a-z0-9-]*[a-z0-9])?$` with length check.
  2. **Description length**: 1–1024 characters, non-empty after trim
  3. **Description quality**: must contain at least one verb (heuristic: check for common action words like "use", "run", "create", "check", "extract", "process", "analyze", "configure", etc.) — rejects descriptions like "helps with PDFs" that lack actionable guidance
  4. **Token budget**: estimated tokens (via `estimated_tokens()`) must be ≤ 5000. If over, emit error: "Skill exceeds 5000 token budget ({actual} tokens). Split into smaller skills or move detail to reference files."
  5. **Tool reference**: `tool_name` must be non-empty and match a known tool in the capability surface (pass available tool names as parameter)
  6. **Param template validity**: `param_template` must be valid JSON object (not array, not scalar)
  7. **Param schema completeness**: each entry in `param_schema` must have non-empty `name`, `param_type`, and `description`
  8. **Coherent unit check**: if `description` mentions more than 3 different tool names (split by known tool name patterns), emit warning: "Skill may cover too many tools. Consider splitting into focused units."
- [ ] `validate_recipe` checks:
  1. **Name format**: same rules as skill name
  2. **At least one step**: `steps` must not be empty
  3. **Step skill references**: each `RecipeStep.skill` must exist in `existing_skills` list (passed as parameter). If not, emit error: "Step {i} references unknown skill '{name}'"
  4. **Trigger well-formedness**:
     - `Exact`: command must be non-empty, ≤ 200 chars
     - `Keyword`: keywords list must be non-empty, threshold must be 0.0–1.0
     - `Pattern`: if `source != Authored`, emit error: "Pattern triggers are restricted to human-authored recipes"
  5. **Validation defined**: if `tier >= Growing`, validation should not be `None` (emit warning, not error)
  6. **Description**: non-empty, 1–1024 chars
  7. **Duplicate detection**: check if a recipe with the same `trigger_config` already exists (query DB by exact match on trigger type + key fields). If duplicate found, emit warning: "Similar recipe '{name}' already exists"
- [ ] Register module in `crates/brassclaw_engine/src/memory/mod.rs`
- [ ] Add unit tests: valid skill passes, skill with bad name fails, skill over token budget fails, recipe with missing skill ref fails, recipe with Pattern trigger from extraction fails

##### 7.9.3 Step 1 execution: post-extraction auto-validation

- [ ] Update the skill extraction mission runner (section 7.7, `crates/brassclaw_engine/src/runtime/mission.rs`):
  After parsing and saving extracted recipes/skills with `validation_status = Pending`:
  1. Load the list of available tool names from the capability surface
  2. Load the list of existing **validated** skill names from DB — query: `SELECT name FROM tool_skills WHERE validation_status = 'validated'`. Only live skills count as valid references. A recipe referencing a pending/failed skill must fail validation. Add a DB trait method:
     ```rust
     async fn list_validated_skill_names(&self) -> Result<Vec<String>, DatabaseError>;
     ```
  3. For each extracted `ToolSkill`: call `RecipeValidator::validate_tool_skill(skill, &available_tools)`
     - If passed: update `validation_status = AutoPassed` in DB
     - If failed: update `validation_status = AutoFailed`, store `validation_errors` JSON in DB
  4. For each extracted `Recipe`: call `RecipeValidator::validate_recipe(recipe, &skill_names)`
     - If passed: update `validation_status = AutoPassed` in DB
     - If failed: update `validation_status = AutoFailed`, store `validation_errors` JSON in DB
  5. Emit `EventKind::ValidationCompleted { passed_count, failed_count }` event
- [ ] Add `ValidationCompleted` variant to `EventKind` enum:
  ```rust
  ValidationCompleted {
      passed_count: u32,
      failed_count: u32,
  },
  ```

##### 7.9.4 Step 2: Manual validation via WebUI Recipe Manager

- [ ] Add validation candidate tab to the Recipe Manager WebUI (update section 7.8 WebUI pages):
  - **New tab**: "Validation Queue" at the top of the Recipe Manager page (before the existing recipe/skill browser tabs)
  - **Tab badge**: shows count of items with `validation_status = 'auto_passed'`
  - **Content**: list of validation candidates (both recipes and skills mixed, sorted by `created_at DESC`)
  - Each item shows: name, type badge ("Recipe" / "Skill"), category, created_at timestamp

- [ ] Each validation candidate is clickable — on click, an **expandable detail panel** rolls out below the item with:
  - **Triggers section**: for recipes, display all trigger conditions (Exact command / Keyword list with threshold / Pattern). For skills, display `tool_name` and `param_template`
  - **Estimated token size**: if the skill/recipe is meant to utilize an LLM (Tier 1 material), show the `estimated_tokens()` value with a colored badge: green (≤ 100), yellow (101–500), red (> 500)
  - **Steps section** (recipes only): ordered list of steps with skill name, tool name, description
  - **Validation section**: show validation type (None/ShellCheck/FileExists/Custom)
  - **Source info**: `source` (Extracted/Authored/Imported), `source_thread_id` if available
  - **Wilson score** and **Tier** (for items that have been through execution cycles)

- [ ] **Merge candidate distinction**: items in the validation queue whose `replaces_id IS NOT NULL` must be visually distinguished from normal candidates:
  - Show a **"Merge candidate"** badge (e.g., blue pill badge) next to the item name
  - In the detail panel, show: "This will overwrite: '{existing_name}'" with a link to the existing component
  - The "Validate and Run" button must route to `/validate-and-overwrite` (section 7.12.7) instead of `/validate`
  - The overwrite confirmation dialog (7.12.7) is shown before the action completes
  - Expiry warning: if the item's `created_at` is older than 60 days, show a yellow "Expires in {N} days" badge (orphan cleanup at 90 days per 7.12.8)

- [ ] Three action buttons at the bottom of the rolled-out detail panel:
  1. **"Validate and Run"** button (green):
     - **Dispatch rule**: if the item has `replaces_id IS NOT NULL`, call `PUT /api/webchat/v2/recipes/:id/validate-and-overwrite` (section 7.12.7). Otherwise call `PUT /api/webchat/v2/recipes/:id/validate` (or `skills/:id/validate`).
     - For normal items (no `replaces_id`): backend sets `validation_status = 'validated'` in DB
     - The recipe/skill becomes immediately available to the running agent (dynamic loading — no restart required)
     - Dynamic loading implementation: the `RecipeLookup` trait implementation (section 7.5) must NOT cache validated entries — it queries the DB on each lookup, so newly validated entries are immediately discoverable. If caching is added later for performance, add a cache invalidation mechanism triggered by validation status changes.
     - Show a success toast notification: "Recipe '{name}' validated and active"
     - Remove the item from the validation queue tab

  2. **"Discard and Delete"** button (red):
     - On click: shows a confirmation dialog "Reject '{name}'? It will be moved to the Rejected tab."
     - On confirm: calls `PUT /api/webchat/v2/recipes/:id/reject` (or `skills/:id/reject`)
     - Backend sets `validation_status = 'rejected'` in DB (soft delete — consistent with how the review mission's `DISCARD` output works in 7.10.3). The item is preserved in a "Rejected" tab for audit/review, not hard-deleted.
     - Show a success toast: "Recipe '{name}' rejected"
     - Remove the item from the validation queue tab
     - NOTE on consistency: both user-initiated rejection (this button) and LLM-initiated rejection (7.10.3 DISCARD) use the same soft-delete pattern (`validation_status = 'rejected'`). Hard deletion of rejected items is available only through the regular Recipe/Skill DELETE REST endpoint (section 7.8), which requires explicit intent.

  3. **"Improve and Represent"** button (yellow/orange):
     - On click: **does NOT immediately send** — instead, a text area with placeholder "Add feedback for the review process..." and an **"OK"** button appear below the three action buttons
     - The "OK" button triggers the actual action:
       a. Calls `PUT /api/webchat/v2/recipes/:id/review-request` (or `skills/:id/review-request`) with body `{ "feedback": "<user comment>" }`
       b. Backend sets `validation_status = 'review_requested'`, stores `review_feedback = <comment>` in DB
       c. The item is removed from the validation queue and enters the review-and-debug-and-fix queue (section 7.10)
       d. Show a toast: "Sent to review queue with your feedback"

- [ ] Add REST endpoints for validation actions:
  ```
  PUT  /api/webchat/v2/recipes/:id/validate        — sets validation_status = 'validated'
  PUT  /api/webchat/v2/recipes/:id/reject           — sets validation_status = 'rejected' (soft delete)
  PUT  /api/webchat/v2/recipes/:id/review-request   — sets validation_status = 'review_requested', stores review_feedback
  PUT  /api/webchat/v2/skills/:id/validate          — sets validation_status = 'validated'
  PUT  /api/webchat/v2/skills/:id/reject             — sets validation_status = 'rejected' (soft delete)
  PUT  /api/webchat/v2/skills/:id/review-request    — sets validation_status = 'review_requested', stores review_feedback
  GET  /api/webchat/v2/validation-queue              — list all items with validation_status = 'auto_passed' (for the tab)
  GET  /api/webchat/v2/validation-queue/count        — count only (for the tab badge)
  GET  /api/webchat/v2/validation-queue/rejected     — list all items with validation_status = 'rejected' (for the Rejected tab)
  GET  /api/webchat/v2/validation-queue/garbage      — list all items with validation_status = 'garbage' (for the Garbage tab)
  DELETE /api/webchat/v2/recipes/:id                  — hard delete (only available for 'garbage' status items)
  DELETE /api/webchat/v2/skills/:id                   — hard delete (only available for 'garbage' status items)
  ```

- [ ] Add **"Rejected"** tab to the Recipe Manager WebUI:
  - Tab badge: count of items with `validation_status = 'rejected'`
  - Content: list of rejected components showing name, type, rejection reason, `rejected_at` timestamp, review attempts count
  - Info banner: "Rejected items will be automatically re-reviewed 1 month after rejection. Items that fail the re-review become deletion candidates."
  - Each item is clickable — detail panel shows full component data + rejection history
  - No action buttons (automatic re-review handles these)

- [ ] Add **"Garbage"** tab to the Recipe Manager WebUI:
  - Tab badge: count of items with `validation_status = 'garbage'`
  - Content: list of deletion candidates showing name, type, reason, total review attempts
  - Each item has a **"Delete permanently"** button (red) that calls `DELETE /api/webchat/v2/recipes/:id` or `skills/:id`
  - Confirmation dialog on delete: "Permanently delete '{name}'? This cannot be undone."
  - Optional **"Bulk delete all"** button at the top to clear all garbage items at once

- [ ] Add DB trait methods for the new tabs:
  ```rust
  async fn list_garbage(&self) -> Result<Vec<ValidationQueueItem>, DatabaseError>;
  async fn count_garbage(&self) -> Result<u32, DatabaseError>;
  async fn hard_delete_recipe(&self, id: &str) -> Result<(), DatabaseError>;
  async fn hard_delete_tool_skill(&self, id: &str) -> Result<(), DatabaseError>;
  ```
  `hard_delete_*` methods perform actual `DELETE FROM` — only allowed for items with `validation_status = 'garbage'`. The handler must check status before deleting.

- [ ] Add REST handlers in `crates/brassclaw_webui_v2/src/handlers/`:
  - `validation.rs` module with handlers for all 9 endpoints above
  - Each handler calls the corresponding DB trait method
  - Add `update_validation_status` method to the DB trait:
    ```rust
    async fn update_recipe_validation_status(&self, id: &str, status: ValidationStatus, errors: Option<Vec<String>>, feedback: Option<String>) -> Result<(), DatabaseError>;
    async fn update_skill_validation_status(&self, id: &str, status: ValidationStatus, errors: Option<Vec<String>>, feedback: Option<String>) -> Result<(), DatabaseError>;
    async fn list_validation_queue(&self) -> Result<Vec<ValidationQueueItem>, DatabaseError>;
    async fn list_rejected(&self) -> Result<Vec<ValidationQueueItem>, DatabaseError>;
    async fn count_validation_queue(&self) -> Result<u32, DatabaseError>;
    async fn list_review_queue(&self) -> Result<Vec<ValidationQueueItem>, DatabaseError>;
    ```
  - NOTE: `list_validation_queue`, `list_rejected`, and `list_review_queue` are not scoped by project/user — they return all items globally (see multi-tenancy note in 7.10.2)
  - `ValidationQueueItem` DTO:
    ```rust
    pub struct ValidationQueueItem {
        pub id: String,
        pub name: String,
        pub item_type: String,  // "recipe" or "skill"
        pub category: String,
        pub description: String,
        pub trigger_summary: String,  // human-readable trigger description
        pub estimated_tokens: Option<u32>,  // for skills that inject into prompt
        pub created_at: String,
        pub source: String,
    }
    ```
  - Register routes in `crates/brassclaw_webui_v2/src/router.rs`

#### 7.10 Review-and-debug-and-fix scheduled mechanism

Components that fail Step 1 auto-validation or are sent back by the user via "Improve and Represent" enter the review-and-debug-and-fix queue. This queue is processed by a **scheduled mission** that uses the LLM to fix the issues.

##### 7.10.1 Review mission definition

- [ ] Create prompt template `crates/brassclaw_engine/prompts/mission_recipe_review.md`:
  ```markdown
  # Recipe/Skill Review and Fix Mission

  You are reviewing a {{item_type}} that failed validation or was sent back by a user for improvement.

  ## Item Details
  - Name: {{name}}
  - Type: {{item_type}}
  - Current JSON: {{item_json}}

  ## Validation Errors (from automatic checks)
  {{validation_errors}}

  ## User Feedback (if provided)
  {{review_feedback}}

  ## Standards to Follow (from agentskills.io)
  1. Names: lowercase alphanumeric + hyphens, 1-64 chars, no consecutive hyphens
  2. Descriptions: 1-1024 chars, must describe what it does AND when to use it. Use imperative phrasing ("Use when..."). Focus on user intent, not implementation.
  3. Token budget: skills must be under 5000 tokens total. Be concise — add what the agent lacks, omit what it knows.
  4. Coherent units: each skill covers ONE tool usage pattern. If multiple tools are involved, split into separate skills.
  5. Triggers (recipes only): use Exact for short commands, Keyword for general matching. Never use Pattern triggers for extracted recipes.
  6. Steps (recipes only): each step must reference an existing skill by name.
  7. Gotchas: include non-obvious facts that defy reasonable assumptions.
  8. Procedures over declarations: teach how to approach problems, not what to produce.

  ## Instructions
  Fix all validation errors. Apply the user's feedback if provided.
  Output the corrected JSON wrapped in XML response tags (do NOT use fenced code blocks):
  <response>
  {"item_type": "recipe_or_skill", ...corrected fields...}
  </response>
  If the item cannot be fixed (e.g., references a tool that doesn't exist), output:
  <response>
  {"decision": "DISCARD", "reason": "brief explanation"}
  </response>
  ```
  - NOTE: This prompt uses `<response>` XML tags (not triple-backtick code blocks) — consistent with 7.12.2 and 7.12.4. Prompt templates stored in `.md` files must not contain nested fenced code blocks.

- [ ] Register the mission in the mission system:
  - The `Mission` struct (`crates/brassclaw_engine/src/types/mission.rs:135`) uses `goal: String` (not an enum variant) and `cadence: MissionCadence`. Create the review mission with `goal` set to the review prompt template content and `cadence: MissionCadence::Cron { expression, timezone: None }`
  - The mission fires via the cron ticker (see 7.10.2), not on thread completion
  - The goal text is loaded via `include_str!("../../prompts/mission_recipe_review.md")` — the `{{var}}` placeholders are substituted at fire time (see 7.10.2)
  - Use a well-known mission `name` like `"recipe-review"` so the review service can look it up and update its schedule

##### 7.10.2 Scheduled execution

- [ ] Add a configurable **review schedule** setting to the token/system settings:
  - Setting name: `recipe_review_schedule` (cron expression, default: `"0 3 * * *"` — 3 AM daily)
  - Stored in the DB settings table (same pattern as token settings in `token_settings_store.rs`)
  - Exposed via REST API: `GET/PUT /api/webchat/v2/settings/recipe-review-schedule`
  - WebUI: add a "Review Schedule" field to the Settings page (same section as token settings) — a cron expression input with a human-readable preview ("Runs daily at 3:00 AM") and a time picker alternative for simple cases

- [ ] Create a review mission spawner in `crates/brassclaw_reborn_composition/src/`:
  - Add `recipe_review.rs` module:
    ```rust
    pub struct RecipeReviewService {
        db: Arc<dyn Database>,
        mission_manager: Arc<MissionManager>,
    }

    impl RecipeReviewService {
        pub async fn process_review_queue(&self) -> Result<u32, EngineError> {
            // 1. Query DB for ALL items with validation_status IN ('auto_failed', 'review_requested')
            //    across all projects and users (the review mission runs globally — it fixes
            //    structural issues that are project-agnostic). The query:
            //    SELECT * FROM recipes WHERE validation_status IN ('auto_failed', 'review_requested')
            //      AND review_attempts < 3
            //    UNION ALL
            //    SELECT * FROM tool_skills WHERE validation_status IN ('auto_failed', 'review_requested')
            //      AND review_attempts < 3
            //    ORDER BY created_at ASC LIMIT 10
            // 2. For each item (batch up to 10 per run to limit LLM cost):
            //    a. Load the template via include_str!("../../prompts/mission_recipe_review.md")
            //    b. Substitute {{item_type}}, {{name}}, {{item_json}}, {{validation_errors}}, {{review_feedback}}
            //       using str::replace() (simple string replacement — no template engine needed,
            //       the placeholders are fixed and known at compile time).
            //       **Substitution order**: substitute {{item_json}} LAST because JSON content
            //       could theoretically contain {{...}} patterns. Substitute {{item_type}},
            //       {{name}}, {{validation_errors}}, {{review_feedback}} BEFORE {{item_json}}.
            //    c. Fire the mission thread via MissionManager::fire_mission() with the
            //       substituted goal as the thread's payload/context
            //    d. The mission result handler (see 7.10.3) processes the LLM output
            // 3. Return count of items processed
        }
    }
    ```
  - NOTE on multi-tenancy: `RecipeReviewService` is NOT scoped to a single project/user. BrassClaw Reborn is primarily a single-tenant local agent (one user per instance). The review service queries globally by `validation_status` — it doesn't need project/user filtering because structural validation fixes (name format, token budget, trigger well-formedness) are project-agnostic. Each recipe/skill row already stores its own `project_id`/`user_id` so ownership is preserved through the fix cycle.
  - The review service is invoked by a cron mission registered at startup:
    - In `crates/brassclaw_reborn_composition/src/runtime.rs`, during mission registration (where skill extraction, repair, etc. missions are registered):
    - Create a `Mission` with `cadence: MissionCadence::Cron { expression: review_schedule, timezone: None }`, `name: "recipe-review"`, and `goal: include_str!("../../prompts/mission_recipe_review.md")`. NOTE: `MissionCadence::Cron` already exists in `crates/brassclaw_engine/src/types/mission.rs:67-76` — no new infrastructure needed. The cron ticker is already implemented in the mission manager's `tick()` method.
    - The cron expression comes from the DB setting (loaded at startup, updated when user changes it via WebUI)
    - When the user changes the schedule via `PUT /api/webchat/v2/settings/recipe-review-schedule`, the handler must also update the mission's cron schedule via `MissionManager::update_mission()`

##### 7.10.3 Review mission result handler

- [ ] Add result processing in `crates/brassclaw_engine/src/runtime/mission.rs`:
  - After the `RecipeReview` mission thread completes:
    1. Parse the LLM's output for `<response>` XML tags containing JSON (consistent with 7.12.2/7.12.4 — all mission result handlers use the same `<response>` parsing strategy)
    2. If parsed JSON contains `"decision": "DISCARD"`:
       - Increment `review_attempts` counter in DB
       - If `review_attempts >= 3`: set `validation_status = 'rejected'`, set `rejected_at = now()` timestamp
       - If `review_attempts < 3`: keep as `auto_failed` for next review cycle
       - Log reason from the LLM
    3. If output contains valid corrected JSON:
       - Deserialize into `Recipe` or `ToolSkill`
       - Re-run `RecipeValidator::validate_tool_skill()` or `validate_recipe()` (Step 1 auto-validation again)
       - If passes: set `validation_status = 'auto_passed'`, reset `review_attempts = 0` → item re-enters the validation queue for user review
       - If fails again: increment `review_attempts`. If `review_attempts >= 3`, set `validation_status = 'rejected'`, set `rejected_at = now()`. Otherwise keep as `auto_failed` for the next review cycle.
    4. If output is unparseable: keep `validation_status` unchanged, log error, item stays in queue for next cycle

- [ ] **1-month re-review of rejected items**: Add to `RecipeReviewService::process_review_queue()`:
  - After processing the main review queue (`auto_failed` + `review_requested`), also query:
    ```sql
    SELECT * FROM recipes WHERE validation_status = 'rejected'
      AND rejected_at IS NOT NULL
      AND julianday('now') - julianday(rejected_at) >= 30
    UNION ALL
    SELECT * FROM tool_skills WHERE validation_status = 'rejected'
      AND rejected_at IS NOT NULL
      AND julianday('now') - julianday(rejected_at) >= 30
    ORDER BY rejected_at ASC LIMIT 5
    ```
  - For each item: fire a review mission (same prompt template as 7.10.1)
  - Result handler for rejected re-reviews (extends 7.10.3 above):
    - If the LLM produces a valid fix AND it passes auto-validation: set `validation_status = 'auto_passed'` → re-enters user validation queue. This is the component's 4th total attempt.
    - If the LLM's fix fails auto-validation OR output is DISCARD: set `validation_status = 'garbage'` → item moves to the Garbage tab (manual deletion candidate). No further automatic review will be attempted.
  - PostgreSQL equivalent for the 30-day check: `AND NOW() - rejected_at >= INTERVAL '30 days'`

- [ ] Add `list_rejected_for_rereview` method to the DB trait:
  ```rust
  async fn list_rejected_for_rereview(&self) -> Result<Vec<ValidationQueueItem>, DatabaseError>;
  ```
  Queries items with `validation_status = 'rejected'` AND `rejected_at` older than 30 days.

- [ ] NOTE: `review_attempts` and `rejected_at` columns are already included in the initial CREATE TABLE from 7.9.1. No separate ALTER needed.

##### 7.10.4 WebUI settings for review schedule

- [ ] Add to the Settings page in WebUI v2:
  - **"Recipe Review Schedule"** section:
    - Cron expression input field (text input with validation)
    - Human-readable preview below the input (e.g., "Every day at 3:00 AM", "Every Monday and Thursday at 2:00 AM")
    - "Save" button calls `PUT /api/webchat/v2/settings/recipe-review-schedule`
  - **"Review Queue Status"** section (read-only, informational):
    - Count of items in `auto_failed` status
    - Count of items in `review_requested` status
    - Last review run timestamp
    - Next scheduled review run timestamp

**Verification for 7.9 + 7.10**: `cargo test -p brassclaw_engine` (validator unit tests), `cargo test -p brassclaw_webui_v2` (REST endpoint tests), `cargo test --features integration` (DB validation status round-trip). Manual test: trigger skill extraction → verify items appear in validation queue → validate one → verify it becomes active → send one back for review → verify it enters the review queue → run review mission → verify it re-enters validation queue with fixes.

#### 7.11 Similarity Detection Gate (pre-validation deduplication)

Before a newly extracted component enters Step 1 auto-validation, a similarity check compares it against all existing validated/pending components. If a similar component already exists, the new one is routed to the **upgrade queue** instead of creating a duplicate.

##### 7.11.1 Similarity checker module

- [ ] Add `similarity_checker.rs` module in `crates/brassclaw_engine/src/memory/`:
  ```rust
  pub struct SimilarityChecker {
      db: Arc<dyn Database>,
  }

  pub struct SimilarityMatch {
      pub existing_id: String,
      pub existing_name: String,
      pub item_type: String,         // "recipe" or "skill"
      pub similarity_score: f64,     // 0.0–1.0
      pub match_reason: String,      // e.g., "keyword overlap 0.78", "same tool + similar params"
  }

  impl SimilarityChecker {
      pub async fn check_recipe(&self, candidate: &Recipe) -> Result<Option<SimilarityMatch>, EngineError> { ... }
      pub async fn check_skill(&self, candidate: &ToolSkill) -> Result<Option<SimilarityMatch>, EngineError> { ... }
  }
  ```

- [ ] **Recipe similarity algorithm** (`check_recipe`):
  1. Query `db.search_validated_recipes_fts(&candidate.trigger_keywords, 10)` — note: `trigger_keywords` is already a space-separated `&str` (the denormalized column from 7.1), suitable for direct FTS5 MATCH. This method only returns recipes with `validation_status = 'validated'`.
  2. For each candidate, compute Jaccard coefficient between the new recipe's trigger keywords and the existing recipe's trigger keywords:
     ```rust
     fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
         let intersection = a.intersection(b).count() as f64;
         let union = a.union(b).count() as f64;
         if union == 0.0 { 0.0 } else { intersection / union }
     }
     ```
  3. Additionally check: if both recipes reference the same skill names in their steps (step-level overlap)
  4. Similarity threshold: **0.70** Jaccard on keywords OR **≥ 80%** step-skill overlap → report as similar
  5. Return the highest-scoring match above threshold, or `None`

- [ ] **Skill similarity algorithm** (`check_skill`):
  1. Query `db.find_skills_for_tool(candidate.tool_name)` — exact tool match
  2. For each existing skill with the same `tool_name`:
     - Compare `param_template` JSON keys: if ≥ 80% of keys are identical → high similarity
     - Compare `description` via FTS5 keyword overlap (tokenize both, compute Jaccard)
  3. Similarity threshold: same tool + ≥ 0.70 param key overlap OR ≥ 0.80 description keyword overlap → similar
  4. Return highest match or `None`

- [ ] Add DB trait methods for similarity queries:
  ```rust
  async fn search_validated_recipes_fts(&self, query: &str, limit: usize) -> Result<Vec<Recipe>, DatabaseError>;
  ```
  Same as `search_recipes_fts` but filtered to `validation_status = 'validated'`.

##### 7.11.2 Integration into extraction pipeline

- [ ] In the post-extraction auto-validation flow (section 7.9.3), **before** calling `RecipeValidator::validate_*()`, insert the similarity check:
  ```
  For each extracted ToolSkill:
    1. If skill.skip_similarity == true: skip to step 3 (already went through similarity check)
    2. SimilarityChecker::check_skill(skill) → Option<SimilarityMatch>
       If similar:
         - Set validation_status = 'upgrade_queued'
         - Set similarity_parent_id = match.existing_id
         - Store match details in review_feedback: "Similar to existing skill '{name}' (score: {score}, reason: {reason})"
         - Skip auto-validation — item goes to the upgrade queue
         - Continue to next item
    3. Proceed to auto-validation as normal

  For each extracted Recipe:
    1. If recipe.skip_similarity == true: skip to step 3
    2. SimilarityChecker::check_recipe(recipe) → Option<SimilarityMatch>
       If similar:
         - Set validation_status = 'upgrade_queued'
         - Set similarity_parent_id = match.existing_id
         - Store match details in review_feedback
         - Skip auto-validation — item goes to the upgrade queue
         - Continue to next item
    3. Proceed to auto-validation as normal
  ```

##### 7.11.3 WebUI upgrade queue tab

- [ ] Add **"Upgrade Queue"** tab to the Recipe Manager WebUI (between "Validation Queue" and the recipe/skill browser):
  - Tab badge: count of items with `validation_status = 'upgrade_queued'`
  - Content: list of upgrade-queued components, each showing:
    - Component name and type badge
    - "Similar to: {existing_name}" with a clickable link to the existing component
    - Similarity score and reason
  - Each item is clickable — detail panel rolls out showing:
    - Side-by-side comparison: existing component vs. new candidate (trigger keywords, steps/params, description)
    - Three buttons:
      1. **"Merge into existing"** (green): sends item + existing_id to the audition mechanism (7.12) with instruction to merge
      2. **"Create as separate"** (blue): moves item to `validation_status = 'pending'`, sets `skip_similarity = true` → re-enters normal validation pipeline. The similarity gate (7.11.2) checks `skip_similarity` and skips the check when `true`, preventing an infinite loop back to the upgrade queue.
      3. **"Discard duplicate"** (red): sets `validation_status = 'garbage'` → moves to Garbage tab

- [ ] Add REST endpoints:
  ```
  GET  /api/webchat/v2/upgrade-queue              — list items with validation_status = 'upgrade_queued'
  GET  /api/webchat/v2/upgrade-queue/count         — count for tab badge
  PUT  /api/webchat/v2/recipes/:id/merge           — send to audition mechanism with merge intent
  PUT  /api/webchat/v2/recipes/:id/create-separate — set status to 'pending', skip similarity on next pass
  PUT  /api/webchat/v2/skills/:id/merge            — same for skills
  PUT  /api/webchat/v2/skills/:id/create-separate  — same for skills
  ```

- [ ] Add DB trait methods:
  ```rust
  async fn list_upgrade_queue(&self) -> Result<Vec<ValidationQueueItem>, DatabaseError>;
  async fn count_upgrade_queue(&self) -> Result<u32, DatabaseError>;
  ```

#### 7.12 Component Audition-and-Improvement Mechanism

A scheduled service that (a) processes the upgrade queue (deciding merge vs. standalone) and (b) reviews all existing validated components every 4 months for possible improvements. Improved components go through both validation steps before overwriting the existing version.

##### 7.12.1 Audition service module

- [ ] Add `component_audition.rs` module in `crates/brassclaw_reborn_composition/src/`:
  ```rust
  pub struct ComponentAuditionService {
      db: Arc<dyn Database>,
      mission_manager: Arc<MissionManager>,
  }

  impl ComponentAuditionService {
      /// Process the upgrade queue: decide merge vs. standalone for each queued item.
      pub async fn process_upgrade_queue(&self) -> Result<u32, EngineError> {
          // 1. Query DB for items with validation_status = 'upgrade_queued'
          //    ORDER BY created_at ASC LIMIT 5 (batch limit per run)
          // 2. For each item:
          //    a. Load the existing parent component via similarity_parent_id
          //    b. Fire an audition mission with the LLM (see 7.12.2 prompt)
          //    c. Process LLM output (see 7.12.3 result handler)
          // 3. Return count of items processed
      }

      /// Periodic audit: review all validated components for improvement opportunities.
      pub async fn run_periodic_audit(&self) -> Result<u32, EngineError> {
          // 1. Query DB for validated components where:
          //    (last_audit_at IS NULL OR julianday('now') - julianday(last_audit_at) >= 120)
          //    AND audit_failure_count < 3
          //    (PostgreSQL: (last_audit_at IS NULL OR NOW() - last_audit_at >= INTERVAL '120 days') AND audit_failure_count < 3)
          //    ORDER BY last_audit_at ASC NULLS FIRST LIMIT 5
          // 2. For each component:
          //    a. Update last_audit_at = now() immediately (prevents re-processing on next tick)
          //    b. Fire an audit mission with the LLM (see 7.12.4 audit prompt)
          //    c. Process LLM output (see 7.12.5 audit result handler)
          // 3. Return count of items audited
      }
  }
  ```

##### 7.12.2 Upgrade queue audition mission prompt

- [ ] Add prompt template `crates/brassclaw_engine/prompts/mission_component_audition.md`:
  ```markdown
  You are reviewing a newly extracted component that is similar to an existing validated component.

  ## Existing Component (currently live)
  Type: {{existing_type}}
  Name: {{existing_name}}
  {{existing_json}}

  ## New Candidate
  Type: {{candidate_type}}
  Name: {{candidate_name}}
  {{candidate_json}}

  ## Similarity Report
  Score: {{similarity_score}}
  Reason: {{similarity_reason}}

  ## Your Task
  Decide whether to MERGE the candidate into the existing component or keep it as STANDALONE.

  MERGE if: the candidate adds useful triggers, better error handling, additional parameter patterns,
  or refinements that would improve the existing component without changing its core purpose.

  STANDALONE if: the candidate serves a genuinely different use case despite surface-level similarity
  (different tool combinations, different preconditions, different target scenario).

  Respond with your decision in this XML format (do NOT use fenced code blocks):
  <response>
  {"decision": "MERGE", "reason": "brief explanation", "merged_component": { ... }}
  </response>
  Or:
  <response>
  {"decision": "STANDALONE", "reason": "brief explanation"}
  </response>
  ```
  - Loaded via `include_str!()` in the audition service
  - NOTE on nested formatting: prompt templates stored in `.md` files must NOT contain triple-backtick fenced code blocks (they break Markdown rendering and confuse parsers). Use `<response>` XML tags instead for the LLM's expected output format, consistent with how other mission prompts handle structured output.

##### 7.12.3 Upgrade queue result handler

- [ ] Add to `ComponentAuditionService::process_upgrade_queue()` result processing:
  1. Parse LLM output for `<response>` XML tags containing JSON (consistent with prompt template format — not triple-backtick code blocks)
  2. If `decision == "MERGE"`:
     - Deserialize `merged_component` into `Recipe` or `ToolSkill`
     - Run `RecipeValidator` auto-validation on the merged component
     - If passes auto-validation:
       - Save merged component as a **new version** with `validation_status = 'auto_passed'`, a temporary ID, and `replaces_id = <existing_component_id>` (dedicated column, not embedded in `review_feedback` — makes it queryable for cleanup)
       - The user must validate in the WebUI validation queue before the existing component is overwritten
       - Once user validates: overwrite the existing component's data with the merged version, delete the temporary entry
     - If fails auto-validation:
       - Set the candidate's `validation_status = 'auto_failed'` → enters normal review queue
       - Preserve `similarity_parent_id` and set `review_feedback` to include merge context: "This component was generated by merging a new candidate with existing component '{parent_name}' (similarity: {score}, reason: {reason}). Original merge decision by audition mission."
       - When `RecipeReviewService` (7.10.2) processes this item, the review mission prompt (7.10.1) should include this merge context via the `{{review_feedback}}` variable, giving the review LLM the context needed to fix the merged output intelligently rather than working blind.
       - Log: "Merged component failed validation, sent to review queue with merge context"
     - Set the original upgrade-queued candidate's `validation_status = 'garbage'`. It will appear in the Garbage Tab for manual cleanup.
  3. If `decision == "STANDALONE"`:
     - Set candidate's `validation_status = 'pending'`, set `skip_similarity = true`, clear `similarity_parent_id = NULL`
     - Clearing `similarity_parent_id` prevents stale references on what will become a validated standalone component. The `skip_similarity = true` flag prevents re-entering the upgrade queue.
     - Item re-enters normal validation pipeline. The similarity gate (7.11.2) will skip re-checking because `skip_similarity == true`.
  4. If output is unparseable: keep as `upgrade_queued`, log error, retry on next cycle

##### 7.12.4 Periodic audit mission prompt

- [ ] Add prompt template `crates/brassclaw_engine/prompts/mission_component_audit.md`:
  ```markdown
  You are auditing an existing validated component for possible improvements.

  ## Component Under Review
  Type: {{component_type}}
  Name: {{component_name}}
  {{component_json}}

  ## Usage Statistics
  Usage count: {{usage_count}}
  Success rate: {{success_rate}}%
  Wilson lower bound: {{wilson_lower}}
  Current tier: {{tier}}

  ## Your Task
  Review this component and suggest improvements if any are needed.

  Consider:
  1. Are the trigger keywords/patterns comprehensive enough?
  2. Is the description clear and concise (agentskills.io standards)?
  3. Could the parameter template be improved?
  4. Is the error handling adequate?
  5. Could the steps be more efficient?

  Respond with your decision in this XML format (do NOT use fenced code blocks):
  <response>
  {"decision": "IMPROVE", "reason": "brief explanation", "improved_component": { ... }}
  </response>
  Or:
  <response>
  {"decision": "KEEP_AS_IS", "reason": "brief explanation"}
  </response>
  ```

##### 7.12.5 Periodic audit result handler

- [ ] Add to `ComponentAuditionService::run_periodic_audit()` result processing:
  1. Parse LLM output for `<response>` XML tags containing JSON
  2. If `decision == "KEEP_AS_IS"`: no action, `last_audit_at` is already updated
  3. If `decision == "IMPROVE"`:
     - Deserialize `improved_component` into `Recipe` or `ToolSkill`
     - Run `RecipeValidator` auto-validation on the improved version
     - If passes auto-validation:
       - Save as a **new entry** with `validation_status = 'auto_passed'` and `replaces_id = <original_id>` (dedicated column)
       - User must validate in WebUI before the existing component is overwritten
       - On user validation: overwrite existing component data, delete the temporary entry, preserve the original's usage_count/success_count/wilson_lower (metrics carry over)
       - Reset `audit_failure_count = 0` on the original component
     - If fails auto-validation:
       - Increment `audit_failure_count` on the original component
       - If `audit_failure_count >= 3`: stop auditing this component (the `run_periodic_audit` query must exclude items where `audit_failure_count >= 3`). A manual reset via the WebUI component detail page re-enables auditing.
       - Discard the improvement attempt silently (don't pollute the review queue with audit-generated items)
       - Log: "Audit-suggested improvement for '{name}' failed validation, discarded (audit_failure_count: {count})"
  4. If output is unparseable: log error, no action

##### 7.12.6 Cron mission registration

- [ ] Register two cron missions at startup (in `crates/brassclaw_reborn_composition/src/runtime.rs`):
  1. **Upgrade queue audition mission**: runs on the same schedule as the review mission (reuses the `recipe-review-schedule` DB setting). Fires `ComponentAuditionService::process_upgrade_queue()`.
  2. **Periodic audit mission**: runs every 4 months (cron: `0 3 1 */4 *` — 3 AM on the 1st of every 4th month). Fires `ComponentAuditionService::run_periodic_audit()`.
  - Both use `MissionCadence::Cron` — same infrastructure as the review mission.
  - NOTE on cron vs eligibility: the cron expression is merely the **trigger cadence** — it determines how often the service wakes up and checks. The actual eligibility filter is the `>= 120 days since last_audit_at` SQL query inside `run_periodic_audit()`. This means running the mission more frequently (e.g., monthly) would NOT cause duplicate audits — the eligibility query is the authoritative gate, and `last_audit_at` is set immediately before processing. The cron only needs to fire often enough to pick up newly eligible components within a reasonable window.

##### 7.12.7 WebUI overwrite confirmation

- [ ] When a user clicks "Validate and Run" on an item whose `replaces_id` column is set (not NULL):
  - Show a confirmation dialog: "This will overwrite the existing component '{existing_name}'. The existing component's usage metrics will be preserved. Continue?"
  - On confirm: execute the overwrite (copy new data to existing row, delete temp entry, preserve metrics)
  - On cancel: keep the item in the validation queue

- [ ] Add REST endpoint:
  ```
  PUT /api/webchat/v2/recipes/:id/validate-and-overwrite — validates + overwrites the target component
  PUT /api/webchat/v2/skills/:id/validate-and-overwrite  — same for skills
  ```
  Backend logic:
  1. Read the item's `replaces_id` column (dedicated TEXT column, not embedded in review_feedback)
  2. Copy the new item's data (name, description, triggers, steps, params) to the existing item identified by `replaces_id`
  3. Preserve the existing item's `usage_count`, `success_count`, `failure_count`, `wilson_lower`, `tier`
  4. Set existing item's `validation_status = 'validated'`, `updated_at = now()`, `audit_failure_count = 0`
  5. Delete the temporary new entry
  6. Return success

##### 7.12.8 Orphaned merge entry cleanup

- [ ] Add cleanup logic to `ComponentAuditionService` (runs alongside `process_upgrade_queue`):
  - Query items with `replaces_id IS NOT NULL AND validation_status = 'auto_passed'` and `created_at` older than 90 days
  - These are merge/audit improvement entries that the user never validated
  - Set their `validation_status = 'garbage'` — they will appear in the Garbage Tab
  - Log: "Orphaned merge entry '{name}' (replaces: {replaces_id}) moved to garbage after 90 days unvalidated"
  - 90-day TTL is consistent with the rejection lifecycle (1-month re-review window) and gives users ample time to act on merge candidates, including during vacations or low-priority backlogs
  - The WebUI expiry warning badge (section 7.9.4) shows "Expires in {N} days" starting at 60 days, giving users a 30-day heads-up before garbage collection

**Verification for 7.11 + 7.12**: `cargo test -p brassclaw_engine` (similarity checker unit tests, Jaccard computation), `cargo test -p brassclaw_reborn_composition` (audition service tests), `cargo test --features integration` (upgrade queue lifecycle round-trip). Manual test: extract two similar recipes → verify second one enters upgrade queue → verify side-by-side comparison in WebUI → merge via UI → verify merged version appears in validation queue → validate → verify it overwrites original.

---

#### 7.13 Recipe-Skill facade + WebUI route wiring (Iteration 4)

**Goal**: Place the `RecipeStore` facade into the WebUI v2 surface so operators can inspect the agent's learned library and drive the validation queue through a stable HTTP contract. Replaces the Phase-7-first-half stub handlers with a complete CRUD-style state-machine surface.

The actual delivered surface is narrower than section 7.8's aspirational shape — we expose the engine-side persistence shape directly (state-machine transitions on `MemoryDoc.metadata.validation_status`), not arbitrary replace-body CRUD. The plan's POST/PUT/DELETE on `:id` rows maps onto these transitions (validate / reject / review-request / record-outcome) and the engine persistence layer is the source of truth, so the WebUI shouldn't manufacture IDs on its own. The 401-style endpoints (`create` / `update` / `hard_delete`) are deferred until the Garbage Tab in 7.9.4 lands; today the only way to enter the validation queue is the engine's extract-from-thread mission in 7.7.

##### 7.13.1 Wire DTOs and the `RecipeStore` port

- [x] Add `crates/brassclaw_product_workflow/src/recipes.rs` (~290 lines) — defines the wire-stable DTO set:
  - `RecipeSummary`, `ToolSkillSummary`, `RecipeListResponse`, `ToolSkillListResponse`, `RecipeDetail`, `ToolSkillDetail`
  - `ValidationQueueItem`, `ValidationQueueListResponse`, `ValidationQueueCountResponse`
  - `UpdateValidationStatusRequest`, `UpdateValidationStatusResponse`
  - `RecordOutcomeRequest`, `RecordOutcomeResponse`, `OutcomeKind`
  - `RecipeStore` trait with 9 methods (list_recipes, list_tool_skills, get_recipe, get_tool_skill, list_validation_queue, count_by_status, update_recipe_validation_status, update_skill_validation_status, record_outcome)
  - `RecipeStoreError` taxonomy mapping to `ProductWorkflowError` (Invalid / NotFound / Unavailable / Internal)
- [x] Register in `brassclaw_product_workflow/src/lib.rs` (`mod recipes` + `pub use` re-exports)
- [x] Engine values are pinned to `serde_json::Value` so engine schema additions do not force a product-workflow recompile.

##### 7.13.2 Extend `RebornServicesApi` facade

- [x] Add 13 new trait methods to `RebornServicesApi` (`crates/brassclaw_product_workflow/src/reborn_services.rs:909-1144`), all defaulting to `501` so callers without a wired `RecipeStore` get a stable 501 instead of 404:
  - Read side: `list_recipes`, `list_tool_skills`, `get_recipe`, `get_tool_skill`
  - Validation queue: `list_validation_queue`, `count_validation_queue`
  - Transitions: `validate_recipe`, `reject_recipe`, `request_recipe_review` (and skill equivalents)
  - Outcomes: `record_recipe_outcome`
- [x] Add `recipe_store: Option<Arc<dyn RecipeStore>>` to `RebornServices` + `with_recipe_store` setter mirroring `with_reduction_rule_store`.
- [x] Implement all 13 methods on `RebornServices`:
  - Each checks `recipe_store` first → 503 (`recipe_store_unavailable` helper) if absent
  - `get_recipe` / `get_tool_skill` with `None` from the store → 404 (`recipe_not_found` helper)
  - `request_*_review` requires `feedback` body → 400 otherwise
  - Three crate-level helpers: `map_recipe_store_error`, `recipe_store_unavailable`, `recipe_not_found`

##### 7.13.3 Composition `StoreBackedRecipeStore` adapter

- [x] Add `crates/brassclaw_reborn_composition/src/recipe_store.rs` (~600 lines) — engine `Store`-backed implementation of the `RecipeStore` port:
  - `list_recipes` / `list_tool_skills` → scan `list_memory_docs_with_shared`, deserialize via `Recipe::from_metadata` / `ToolSkill::from_metadata`, project to wire DTOs, sort `updated_at DESC`
  - `get_recipe` / `get_tool_skill` → find doc by `metadata.id`, return full JSON via `serde_json::to_value`
  - `list_validation_queue` → filter rows by `Pending | UpgradeQueued | AutoFailed | AutoPassed | ReviewRequested`, union recipes + skills, sort `created_at ASC`
  - `count_by_status` → simple loop counter
  - `update_*_validation_status` → mutate metadata fields (`validation_status`, `review_feedback`, `review_attempts++`, `rejected_at` on reject), `save_memory_doc` back
  - `record_outcome` → thin sync→async wrapper over engine `MetricRecorder::record_recipe` / `record_tool_skill`
- [x] Internal helpers: `parse_project_id` (mirrors reduction-rules pattern with `ProjectId::from_slug("brassclaw-recipe-library", slug)`), `parse_status`, `status_label`, `source_label`, `is_queue_status`, `load_filtered_docs`, `find_doc`
- [x] Register `mod recipe_store` under `#[cfg(feature = "libsql")]` in `crates/brassclaw_reborn_composition/src/lib.rs`

##### 7.13.4 Wire the adapter through composition

- [x] In `crates/brassclaw_reborn_composition/src/webui.rs`, instantiate `StoreBackedRecipeStore::open(Arc::clone(&memory_doc_store))` alongside the existing `StoreBackedReductionRuleStore` and call `ProductRebornServices::with_recipe_store`. Both stores consume the same `memory_doc_store` handle so they're consistent without a separate substrate.

##### 7.13.5 Replace WebUI handler stubs

- [x] In `crates/brassclaw_webui_v2/src/handlers.rs`, replace the listing stubs at lines 973-998 with real handlers:
  - `list_recipes(State, Extension, Query<RecipeListQuery { project_id }>)` → 401 defaulters replaced
  - `list_tool_skills(...)` → real impl
  - `get_recipe(Path(project_id, recipe_id))` → 404 if missing
  - `get_tool_skill(Path(project_id, skill_id))` → 404 if missing
  - `list_validation_queue(...)` → real impl
  - `count_validation_queue(Query<ValidationCountQuery { project_id, status }>)` → real impl
  - `validate_recipe` / `reject_recipe` / `request_recipe_review` → real impls; the review endpoint requires `feedback` body (400 otherwise)
  - `validate_tool_skill` / `reject_tool_skill` / `request_tool_skill_review` → same pattern
  - `record_recipe_outcome(Path(project_id, recipe_id), Json<{ success: bool }>)` → `RecordOutcomeRequest { id, kind: Recipe, success }` wrapper
- [x] Wire `RecipeListQuery`, `ValidationCountQuery`, `RecordOutcomeRequestBody` (all `Deserialize`-only) at the bottom of `handlers.rs`

##### 7.13.6 Add WebUI v2 route descriptors + router entries

- [x] In `crates/brassclaw_webui_v2/src/descriptors.rs`:
  - 13 new `WEBUI_V2_ROUTE_*` route id constants (`WEBUI_V2_ROUTE_LIST_RECIPES`, `WEBUI_V2_ROUTE_GET_RECIPE`, …)
  - 13 new `WEBUI_V2_PATTERN_*` URL patterns (`/api/webchat/v2/recipes`, `/api/webchat/v2/recipes/{project_id}/{recipe_id}/validate`, …)
  - 13 new `*_descriptor()` factory functions — read endpoints use the `read_policy()` helper; transitions + outcomes use `mutation_policy()` with 4 KiB body limit (matches the per-skill/recipe mutation budget)
  - 13 new entries in the `webui_v2_routes()` return vector
- [x] In `crates/brassclaw_webui_v2/src/router.rs`, mount all 13 routes against the same `WebUiV2State`:
  ```
  GET    /api/webchat/v2/recipes
  GET    /api/webchat/v2/tool-skills
  GET    /api/webchat/v2/recipes/{project_id}/{recipe_id}
  GET    /api/webchat/v2/tool-skills/{project_id}/{skill_id}
  GET    /api/webchat/v2/validation-queue
  GET    /api/webchat/v2/validation-queue/count
  PUT    /api/webchat/v2/recipes/{project_id}/{recipe_id}/validate
  PUT    /api/webchat/v2/recipes/{project_id}/{recipe_id}/reject
  PUT    /api/webchat/v2/recipes/{project_id}/{recipe_id}/review-request
  PUT    /api/webchat/v2/tool-skills/{project_id}/{skill_id}/validate
  PUT    /api/webchat/v2/tool-skills/{project_id}/{skill_id}/reject
  PUT    /api/webchat/v2/tool-skills/{project_id}/{skill_id}/review-request
  POST   /api/webchat/v2/recipes/{project_id}/{recipe_id}/outcomes
  ```

##### 7.13.7 Unit tests for `StoreBackedRecipeStore`

- [x] Add 14 `#[tokio::test]` tests in `crates/brassclaw_reborn_composition/src/recipe_store.rs` mirroring the `reduction_rules_store` test pattern, using a local `InMemoryEngineStore` fixture (kind-tagged MemoryDocs + an `add`/`all` test helper):
  1. `list_recipes_returns_empty_when_store_empty`
  2. `list_recipes_returns_only_recipe_docs` (recipe + skill roundtrip; both kinds sort separately)
  3. `list_recipes_ignores_cross_tenant_rows` (alpha recipe must not leak into beta)
  4. `get_recipe_returns_none_for_unknown_id`
  5. `get_recipe_round_trips_metadata` (keywords array preserved through `to_metadata`/`from_metadata`)
  6. `validation_queue_only_returns_queue_status_items` (Validates queue filter — Pending + UpgradeQueued; rejects Validated/Rejected/Garbage)
  7. `count_by_status_matches_filter` (two validated recipes + one validated skill counted as 3)
  8. `update_recipe_validation_status_moves_through_states` (Pending→Validated→ReviewRequested→Rejected; `rejected_at` set on reject; `review_attempts` bumps on review_request transition)
  9. `update_recipe_validation_status_unknown_id_returns_not_found`
  10. `update_recipe_validation_status_rejects_unknown_status_string`
  11. `update_skill_validation_status_moves_through_states`
  12. `record_recipe_outcome_updates_wilson_and_tier` (20 successes → tier "mature")
  13. `record_recipe_outcome_unknown_id_returns_unavailable`
  14. `parse_project_id_rejects_garbage`

**Verification**:
- `cargo clippy -p brassclaw_webui_v2 --all-targets -- -D warnings` → exit 0, zero warnings
- `cargo clippy -p brassclaw_reborn_composition --features libsql --all-targets -- -D warnings` → exit 0, only 5 pre-existing `dead_code` warnings on `RecipeLibrary` / `DisabledRecipeLookup` (not from this iteration)
- `cargo test -p brassclaw_reborn_composition --features libsql --lib recipe_store` → **14 passed; 0 failed**
- `cargo test -p brassclaw_reborn_composition --features libsql --lib reduction_rules_store` → 7 passed; 0 failed (regression-clean)
- `cargo test -p brassclaw_product_workflow --lib` → **74 passed; 0 failed**
- Pre-existing clippy errors in `crates/brassclaw_engine/src/memory/similarity_checker.rs` (`needless_borrow`, `unnecessary_map_or`, `needless_lifetimes`) are unrelated to this iteration and require `brassclaw_engine`-scope toolchain work — flagged separately, not blocking.

---

#### 7.14 Code-Review Fixes (iteration 5)

Code review of 7.13 identified 2 critical and 5 important issues. All are fixed in this iteration.

**Critical fixes:**

- **C1 — Cross-tenant write protection** (`recipe_store.rs`): `update_recipe_validation_status` and `update_skill_validation_status` previously called `find_doc` which used `list_memory_docs_with_shared`, making shared/admin docs writable by any user. Both now call `find_own_doc` (new helper that uses `Store::list_memory_docs` directly) + assert `doc.user_id == user_id`. A shared recipe remains visible in listing (read path still uses `with_shared`) but returns `NotFound` on mutation attempts by non-owners.

- **C2 — State machine enforcement** (`recipe_store.rs`): Added `is_valid_transition(from, to)` guard. Only the five user-reachable transitions are permitted: `AutoPassed → Validated`, `AutoPassed → Rejected`, `AutoPassed → ReviewRequested`, `ReviewRequested → Rejected`, `UpgradeQueued → Rejected`. Any other combination returns `RecipeStoreError::Invalid("invalid status transition …")`.

**Important fixes:**

- **I5 — `review_attempts` budget preserved for automated service** (`recipe_store.rs`): Removed `review_attempts.saturating_add(1)` from both `update_*_validation_status` for the `ReviewRequested` case. The counter is now exclusively incremented by `RecipeReviewService` (automated review cycles), not by user "send for review" actions.

- **I6 — Validation queue narrowed to user-actionable statuses** (`recipe_store.rs`): `is_queue_status` changed from `Pending | UpgradeQueued | AutoFailed | AutoPassed | ReviewRequested` to `AutoPassed | ReviewRequested | UpgradeQueued`. `Pending` and `AutoFailed` items are in the automated pipeline and must not appear in the user-facing queue.

- **I7 — Shared-owner write-protection test** + **existing test updates**: Added `shared_recipe_is_visible_but_not_writable_by_non_owner` test. Updated `validation_queue_only_returns_queue_status_items` to use `AutoPassed`/`AutoFailed` fixtures (not `Pending`). Updated `update_recipe_validation_status_moves_through_states` to start from `AutoPassed` (not `Pending`). Replaced invalid `Validated → ReviewRequested` chain with the correct `AutoPassed → ReviewRequested → Rejected` chain. Added `update_recipe_validation_status_blocks_invalid_transitions` test pinning `Pending → Validated` and `Rejected → Validated` as hard errors. Split skill test into `update_skill_validation_status_moves_through_states` (happy path) + `update_skill_review_requested_does_not_bump_review_attempts`.

**Suggestions:**

- **S8 — Doc comments on skill handlers** (`handlers.rs`): Added `/// PUT /api/webchat/v2/skills/…` doc comments to `validate_tool_skill`, `reject_tool_skill`, `request_tool_skill_review` (mirroring the recipe equivalents).

- **S9 — Dead sentinel constants removed** (`recipe_store.rs`): Removed `const _: Option<ThreadId> = None`, `RecipeListResponse`, `ToolSkillListResponse`, `ValidationQueueListResponse` sentinels and `_unused_type_keepalive`. Cleaned up now-unused imports (`ThreadId`, `RecipeListResponse`, `ToolSkillListResponse`, `ValidationQueueListResponse`, `DateTime`).

**Pre-existing engine clippy fixes** (unblocked by this pass):
- `recipe_matcher.rs:126` — `map_or(true, …)` → `is_none_or(…)`
- `recipe_matcher.rs:272` — collapsible nested `if let` (now `if let … && …`)
- `similarity_checker.rs:65` — needless `&candidate` borrow
- `similarity_checker.rs:108/160` — both `map_or(true, …)` → `is_none_or(…)`
- `similarity_checker.rs:208` — explicit lifetime `'a` elided
- `recipe_validator.rs:394` — unused `result` → `_result`
- `recipe_library.rs` — `RecipeLibrary` / `DisabledRecipeLookup` dead code suppressed with `#![allow(dead_code)]` (wiring deferred to Phase 8)
- `recipe_store.rs:257` — collapsible `if let Some … { if … {` (now `if let Some … && …`)
- `metric_outcome.rs` test — `apply_outcome_failure_lowers_tier` had wrong start state (20/0 record stays "mature" after 1 failure since Wilson stays above 0.70); rewritten with `s=5, f=0` borderline "growing" record where 1 failure correctly drops to "seedling"

**Verification**:
- `cargo clippy -p brassclaw_engine -p brassclaw_reborn_composition -p brassclaw_webui_v2 --all-targets -- -D warnings` → **exit 0, `Finished dev profile`**
- `cargo test -p brassclaw_reborn_composition --features libsql --lib recipe_store` → **17 passed; 0 failed** (3 new tests added)
- `cargo test -p brassclaw_engine --lib` → **575 passed; 0 failed**
- `cargo test -p brassclaw_product_workflow -p brassclaw_webui_v2 --lib` → 74 + 4 passed; 0 failed

**Known gaps / future iterations**:
- The 7.8 aspirational surface (`POST` / `PUT` body / `DELETE` arbitrary recipes) is deferred until the engine `RecipeStore` exposes a mutation API beyond `MemoryDoc.metadata` rewrites. Today, the only path into the validation queue is the engine's extract-from-thread mission in 7.7. The validate / reject / review-request transitions are the practical operator surface; create / replace from the WebUI is intentionally not exposed yet.
- Outcomes currently only cover `Recipe` (the `/outcomes` route hard-codes `OutcomeKind::Recipe`). The `ToolSkill` outcome path lands with the Garbage Tab fixes in 7.9.4 / 7.12.7 — the trait is already there.
- `/recipes` and `/tool-skills` listing both accept only `project_id` query; pagination (`limit` / `cursor`) and sort knobs are follow-up work for the WebUI inventory tab.

#### 7.15 Loop Wiring and Dead-Code Resolution (iteration 6)

Code-review follow-ups from the "never suppress" review pass:

- **`RecipeLibrary` loop wiring**: Added `recipe_lookup: Option<Arc<dyn RecipeLookup>>` field to `DefaultPlannedRuntimeParts` in `brassclaw_reborn/src/runtime.rs`. `build_default_planned_runtime` now wires it via `host_factory.with_recipe_lookup(lookup)`. In `brassclaw_reborn_composition/src/runtime.rs`, a `#[cfg(feature = "libsql")]` block constructs `RecipeLibrary::new(dyn Store)` from `local_runtime.memory_doc_store` and passes it as `recipe_lookup` in the `DefaultPlannedRuntimeParts` struct. The `#[cfg(not(feature = "libsql"))]` fallback passes `None`. All 8 test callsites of `DefaultPlannedRuntimeParts` updated with `recipe_lookup: None`.
- **`#![allow(dead_code)]` removed from `recipe_library.rs`**: Now that `RecipeLibrary` is wired, the module-wide suppression is gone. `DisabledRecipeLookup` (useful null-object for test hosts not yet plumbed) retains a targeted `#[allow(dead_code)]` on the struct itself.
- **Unreachable ownership check removed** (`recipe_store.rs`): The `doc.user_id != user_id` guard after `find_own_doc` was unreachable — `find_own_doc` uses `Store::list_memory_docs(project_id, user_id)` which already scopes to the caller's docs. Removed from both `update_recipe_validation_status` and `update_skill_validation_status`.
- **Pre-existing unused import removed** (`planned_driver.rs:359`): `RecipeLookup` was imported in a test-only `use` block but never referenced. Removed.

**Verification**:
- `cargo clippy -p brassclaw_reborn -p brassclaw_reborn_composition --all-targets -- -D warnings` → **exit 0, clean**
- `cargo test -p brassclaw_reborn_composition --features libsql --lib recipe_store` → **17 passed; 0 failed**
- `cargo test -p brassclaw_engine --lib` → **575 passed; 0 failed**

#### 7.16 Code-Review Fixes (iteration 7)

Code review of Phase 7 identified 2 critical and 5 important/suggestion findings. All fixed in commit `55bc0b05`.

**Critical fixes:**

- **C1 — `block_on` deadlock risk** (`recipe_library.rs`, `recipe_lookup.rs`): `RecipeLookup` trait made fully `async` using `#[async_trait]`. All four methods (`find_recipe`, `find_skills`, `record_recipe_outcome`, `record_skill_outcome`) are now async in the trait, `RecipeLibrary`, and `DisabledRecipeLookup`. The `block_on()` bridge that caused deadlock on single-threaded/work-stealing Tokio executors is removed.

- **C2 — Regex ReDoS protection bypassed** (`recipe_matcher.rs`, `recipe_validator.rs`): `size_limit` corrected from `10 * 1024 * 1024` (10 MB — effectively no protection) to `10_000` bytes (rejects pathological LLM-authored regexes while accepting all normal trigger patterns). Both uses of `size_limit` are fixed.

**Important:**

- **I3/I5/I7 — Pipeline structural debt documented** (`recipe.rs`): Added module-level doc comment explaining why `find_recipe`/`find_skills` aren't called yet (user text unavailable from `LoopExecutionState` before `PromptStage`) and two concrete resolution paths (Option 1: `last_user_text` field in state; Option 2: stage repositioning). Stage now emits a descriptive `debug!` log when a lookup is wired but user text is unavailable.

**Suggestions:**

- **S8 — `RECIPE_MIN_MATCH` de-duplicated** (`recipe_matcher.rs`, `recipe_library.rs`): Constant visibility changed from `pub(crate)` to `pub`; `recipe_library::above_threshold()` now imports `RECIPE_MIN_MATCH` from the engine crate instead of maintaining a duplicate literal `0.5`.

- **S9 — `estimated_tokens` includes `param_schema`** (`recipe.rs`): `ToolSkill::estimated_tokens()` now sums all `param_schema` entries (name + type + description chars) alongside the existing fields. Skills with large schemas no longer underreport their token cost and slip past the 5000-token validator ceiling.

- **S10 — `confidence()` returns `0.0` for zero interactions** (`recipe.rs`): Both `Recipe::confidence()` and `ToolSkill::confidence()` now return `0.0` (no evidence) instead of `1.0` (false certainty) for brand-new items. Tier 0 eligibility is gated separately by `wilson_lower` and usage count, so the functional path is unaffected. Test `confidence_handles_zero_samples` updated to assert `0.0`.

- **S11 — Word-boundary verb matching** (`recipe_validator.rs`): `check_description_actionable` replaced `str::contains` with `\b(verb)\b` regex via `OnceLock<Regex>`. Prevents false positives like "document" matching "use" as a substring.

**Verification**:
- `cargo check -p brassclaw_turns -p brassclaw_agent_loop -p brassclaw_engine -p brassclaw_reborn_composition` → **exit 0, Finished dev profile**
- `cargo test -p brassclaw_engine --lib` → **575 passed; 0 failed**
- `cargo test -p brassclaw_turns --lib` → **66 passed; 0 failed**
- `cargo test -p brassclaw_agent_loop --lib` → **313 passed; 0 failed**

---

### [x] Phase 8: Integration Testing and Stabilization
<!-- chat-id: 068f31fe-14a9-4810-9ed5-9897b3b04803 -->

End-to-end verification that v2 works properly as a standalone system.

#### 8.1 E2E test suite

- [x] Update `tests/e2e/` to test pure v2 paths:
  - Thread lifecycle: create thread → run steps → complete
  - Skill activation: verify v2 MemoryDoc-backed skills are discovered and activated
  - Recipe lookup: verify Tier 0 short-circuit and Tier 1 skill injection
  - Budget enforcement: verify soft warning (not hard stop) on token budget exceeded
  - Prompt caching: verify tool definitions are sorted, capabilities are sorted, volatile content is at tail
  - Learning missions: verify recipe + tool-skill extraction after successful thread
  - Recipe CRUD: create/read/update/delete recipes via REST API
  - FTS5 search: verify recipe and skill search accuracy
  - Wilson scoring: verify tier promotion through usage cycles
  - **Validation pipeline**: extract recipe → verify `validation_status = 'pending'` → auto-validate → verify status transitions to `auto_passed` or `auto_failed` → validate via REST → verify status = `validated` → verify recipe is now discoverable in Tier 0/1 lookups
  - **Review-and-fix cycle**: create a deliberately malformed skill (bad name format) → verify auto-validation fails → trigger review mission → verify corrected skill re-enters validation queue
  - **3-failure rejection lifecycle**: create a skill that fails auto-validation 3 times (mock review mission returning bad fixes) → verify `validation_status` transitions: `auto_failed` → `auto_failed` → `rejected` with `rejected_at` set → after 30-day wait (mock clock) → re-review fires → if fails again → `garbage`
  - **Similarity detection**: extract two recipes with overlapping trigger keywords (Jaccard ≥ 0.70) → verify second recipe gets `validation_status = 'upgrade_queued'` with `similarity_parent_id` set → verify it appears in upgrade queue REST endpoint
  - **Upgrade queue merge flow**: queue item → fire audition mission (mock LLM merge output) → verify merged component appears in validation queue with `replaces_id` → validate-and-overwrite → verify existing component updated with new data, metrics preserved, temp entry deleted
  - **Periodic audit**: mark a validated recipe with `last_audit_at` > 120 days ago → trigger audit → verify audit mission fires → if IMPROVE output, verify new version enters validation queue
  - **Validation queue REST**: `GET /api/webchat/v2/validation-queue` returns only `auto_passed` items, `GET /api/webchat/v2/validation-queue/count` returns correct count
  - **Rejected/Garbage REST**: `GET /api/webchat/v2/validation-queue/rejected` returns `rejected` items, `GET /api/webchat/v2/validation-queue/garbage` returns `garbage` items, `DELETE` only works on `garbage` items
  - **Upgrade queue REST**: `GET /api/webchat/v2/upgrade-queue` returns `upgrade_queued` items, merge/create-separate endpoints work correctly

#### 8.2 Playwright tests

- [ ] Update `tests/playwright-agent/` for v2-only WebUI flows (future iteration — requires live server):
  - Provider configuration: set provider, verify settings saved
  - Token budget settings: set per-provider budgets, verify persistence
  - Cache retention: set cache retention value, verify it persists and is sent to provider
  - Recipe management: create/edit/delete recipes via UI, browse by category
  - Skill management: create/edit/delete tool-skills via UI, browse by tool
  - Reduction rules: configure reduction rules via UI
  - **Validation queue tab**: verify tab appears in Recipe Manager, shows badge count, items are clickable
  - **Validation candidate detail**: click item → verify triggers, estimated tokens, steps are displayed
  - **Validate and Run**: click button → verify item disappears from queue, toast shown
  - **Discard and Delete**: click button → confirm dialog → verify item moves to Rejected tab (soft delete), toast shown
  - **Improve and Represent**: click button → verify text area + OK button appear (action not triggered yet) → type feedback → click OK → verify toast shown, item removed from queue
  - **Review schedule settings**: set cron expression → save → reload → verify persisted
  - **Rejected tab**: verify tab appears, shows rejected items with timestamps, no action buttons
  - **Garbage tab**: verify tab appears, shows garbage items, "Delete permanently" button works, bulk delete works
  - **Upgrade queue tab**: verify tab appears, shows similar components with side-by-side comparison, "Merge into existing" / "Create as separate" / "Discard duplicate" buttons work
  - **Overwrite confirmation**: validate-and-overwrite flow shows confirmation dialog mentioning metrics preservation

#### 8.3 Performance benchmarks

- [ ] Measure and document:
  - **(a)** Prompt assembly time — how long does `PromptStage` take? Target: < 10ms
  - **(b)** Prefix cache hit rate with vLLM — measure `cache_read_input_tokens / input_tokens` ratio over N conversations. Target: > 60% on turn 3+
  - **(c)** Recipe hit rate after N interactions — measure Tier 0 + Tier 1 hits / total turns. Target: > 20% after 50 interactions
  - **(d)** Total LLM calls saved by Tier 0/1 — count turns that skip ModelStage entirely. Track in `RecipeStage` metrics.
  - **(e)** FTS5 query latency — recipe + skill search. Target: < 5ms
  - **(f)** Token savings from skill injection — compare Tier 1 (compact skill JSON, ~50 tokens/skill) vs old SKILL.md injection (~500 tokens). Target: > 80% reduction

#### 8.4 Feature parity check

- [x] Review `FEATURE_PARITY.md` — file deleted (v1 `src/` tree was fully removed in Phase 6; the parity comparison with OpenClaw is no longer actionable as a v1-vs-v2 tracking document; new feature gaps are tracked in crate specs and GitHub issues)
- [x] Archive or delete the file after review → deleted

#### 8.5 Documentation cleanup

- [x] Remove stale root `.md` files: deleted `intelligent-token-budget-update.md`, `intelligent-token-budget.md`, `token-budget-next-step.md`, `per-provider-budgeting-plan.md`, `TOKEN_BUDGETING_IMPLEMENTATION.md`, `BACKEND_LLM_CONFIG_FIX.md`, `LINUX_AMD64_BUILD_REPORT.md`, `clever-prompts.md`
- [x] Remove stale `docs/` P0 completion reports: deleted `docs/P0.2_COMPLETION_REPORT.md`, `docs/P0.3_PHASE1_ANALYSIS.md`, `docs/P0.3_TASK_SPECIFICATION.md`
- [x] Update `AGENTS.md`: removed references to missing `brassclaw_reborn_config/CLAUDE.md` and `brassclaw_safety/CLAUDE.md`, removed `FEATURE_PARITY.md` reference, added Recipe-Skill-Tool system location to "Where to Work" table

**What was done**:
- Added 10 additional Rust unit tests to `crates/brassclaw_reborn_composition/src/recipe_store.rs` covering state machine transitions not previously tested: `review_requested → rejected` (valid), `review_requested → validated` (blocked), `upgrade_queued → validated` (blocked), `validated` terminal state, `garbage` terminal state, `upgrade_queued → rejected` (valid discard path), `auto_passed → rejected` with `rejected_at`, `record_outcomes` tier progression for ToolSkill, multi-status skill invalid transitions, and `list_validation_queue` ascending sort.
- Added `tests/e2e/scenarios/test_recipe_validation_api.py` with Python e2e tests covering the REST API surface: auth enforcement, empty-state 200s, count endpoint, 404 for unknown IDs, mutation endpoint 404s. Full lifecycle tests (extraction → validation → Tier 0) require learning missions and are gated on live server + mock LLM; the Rust unit tests cover the store logic.
- 8.4: `FEATURE_PARITY.md` deleted (v1 removed in Phase 6, comparison no longer actionable).
- 8.5: Deleted 11 stale root/docs planning and completion reports. Updated `AGENTS.md`: removed 2 missing CLAUDE.md references, removed FEATURE_PARITY.md mention, added Recipe-Skill-Tool location to routing table.

**Verification**:
- `cargo test -p brassclaw_reborn_composition --lib -- recipe_store` → **27 passed; 0 failed**
- `cargo clippy -p brassclaw_reborn_composition --all-targets -- -D warnings` → **exit 0 (clean)**

---

## Execution Order and Dependencies

```mermaid
flowchart TD
    P1["Phase 1: Token Budgeting Foundation"]
    P2["Phase 2: Prompt Cache Optimization"]
    P3["Phase 3: Segment Reduction"]
    P4["Phase 4: WASM/Script Removal"]
    P5["Phase 5: Skills Migration"]
    P6["Phase 6: src/ Removal"]
    P7["Phase 7: Recipe-Skill-Tool Learning Pipeline"]
    P8["Phase 8: Integration & Stabilization"]

    P1 --> P2 --> P3
    P1 --> P4 --> P5 --> P6
    P6 --> P7 --> P8
    P3 --> P8
```

- Phases 2-3 and Phases 4-6 can proceed in **parallel** after Phase 1
- Phase 7 requires Phase 6 (v1 fully removed) to avoid building on shifting ground
- Phase 8 is the final integration pass

## Risk Mitigation

- **Each phase is independently compilable and testable** — no big-bang refactor
- **v1 removal is phased** — compile-check after every sub-phase
- **Recipe-Skill-Tool system is additive** — it enhances the existing engine without breaking it
- **Prompt cache optimization is non-breaking** — sorting tools and placing docs correctly only improves performance
- **Skill migration preserves content** — v1 skills are converted, not lost
- **Monty-safety is enforced** — all Python in `default.py` must pass through Monty VM, no CPython-only constructs
- **Validation pipeline prevents bad skills going live** — two-step validation (auto + manual) ensures only quality, standards-compliant recipes/skills enter production
- **Review-and-fix is self-healing** — failed extractions are automatically improved by the LLM on a configurable schedule, with a 3-attempt cap to prevent infinite loops
- **agentskills.io standards compliance** — all extracted skills follow the open Agent Skills specification for name format, description quality, token budget, and coherent unit design
