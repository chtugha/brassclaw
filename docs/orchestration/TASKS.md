> **Current scope / source correction — 2026-11-26 (F154):** Closed historical orchestration snapshot. Stale ASSIGNED/summary counts in OUTBOX do not override terminal TASKS states or authorize new workers. No active worker polling was demonstrated. Current Screen starter/helper and single-leading-chat policy supersede old direct Screen launch/delegation commands; preserve the old messages as dated evidence. See [implementation-status.md](../implementation-status.md) for current scope.

> **Current scope / source correction — 2026-11-26 (F66):** Closed historical task register. Its boot-qualification results describe that run; they are not a new startup Validator assignment or full present Step-6 acceptance. Since 2026-11-15 canonical shipped validation transfers at installation. Preserve the recorded results; use the current owning plans for remaining work. See [implementation-status.md](../implementation-status.md) for current scope.

> **Historical coordination journal (F03):** Historical package-coordination record; the package orchestrator is retired. Do not poll, assign, execute old build commands or resume work from this journal. Follow [development-policy.md](../development-policy.md) and its current Screen contract. Old open/assigned rows record their original state, not a new assignment or evidence of completion.

# TASKS — Active and Completed Task Registry

| ID | Title | Package | Status | Assigned | Completed | Blocked by |
|----|-------|---------|--------|----------|-----------|------------|
| TASK-002 | Investigate PgCompositionPort production wiring scope | PKG-G | DONE | 2026-11-01 | 2026-11-01 | none |
| TASK-003 | Remove run_q1_validation legacy path | PKG-H | DONE | 2026-11-01 | 2026-11-01 | none |
| TASK-004 | Integration test T1–T5 for run_q1_validation_retained | PKG-I | DONE | 2026-11-01 | 2026-11-01 | none |
| TASK-005 | Qualify L013–L025 shell/git component exports | PKG-L-A | DONE | 2026-11-01 | 2026-11-02 | none |
| TASK-006 | PgCompositionPort production wiring — locate constructor chain | PKG-G2 | CLOSED | 2026-11-01 | 2026-11-02 | Invalid premise: compose is read-only; no validator_bridge needed |
| TASK-007 | PgCompositionPort wire into global_task_factory drive path | PKG-G3 | CLOSED | 2026-11-01 | 2026-11-02 | Invalid premise: Q1 kicks already fire from create_and_submit paths |
| TASK-008 | Add validator_bridge to PgCompositionPort struct and constructor | PKG-G3 | CLOSED | 2026-11-02 | 2026-11-02 | Invalid: compose path is read-only; no Q1 kick needed |
| TASK-009 | Audit and qualify L026–L050 component body exports | PKG-L-B | DONE | 2026-11-02 | 2026-11-02 | none |
| TASK-010 | Wave-3 audit: identify next bounded packages | PKG-AUDIT-3 | DONE | 2026-11-02 | 2026-11-02 | none |
| TASK-011 | Commit implementation-status update for wave-2 audit findings | PKG-DOC | DONE | 2026-11-02 | 2026-11-02 | none |
| TASK-012 | L010 builtin.file_exists: Rust primitive + schema + seed rows + test updates | PKG-L010 | DONE | 2026-11-02 | 2026-11-02 | none |
| TASK-013 | content_checksum for pc_row()/skill_row() helpers + ToolSkill auto-compute | PKG-TS-CHECKSUM | DONE | 2026-11-02 | 2026-11-02 | none |
| TASK-014 | L010 file_exists in bootstrap_l013_approval TOOL_CALLING_PAIRS | PKG-L010-APPROVAL | DONE | 2026-11-02 | 2026-11-02 | none |
| TASK-015 | Validator Step 7-A: class-specific PC bodies for all 8 class routes | PKG-VALIDATOR-STEP7 | DONE | 2026-11-02 | 2026-11-02 | none |
| TASK-016 | L001–L006 filesystem + L011–L012 path helpers in bootstrap_l013_approval | PKG-L001-APPROVAL | DONE | 2026-11-02 | 2026-11-02 | none |
| TASK-017 | Trigger management PairSpecs in bootstrap_l013_approval | PKG-TRIGGER-APPROVAL | DONE | 2026-11-01 | 2026-11-01 | none |
| TASK-018 | Validator Step 7-B: negative fixture tests per class route | PKG-VALIDATOR-STEP7B | DONE (source) | 2026-11-01 | 2026-11-01 | live exec → TASK-020 |
| TASK-019 | Security grep leaf skill pairing + 3 PairSpecs | PKG-SECURITY-APPROVAL | DONE | 2026-11-01 | 2026-11-01 | none |
| TASK-020 | ITEM-C: build monty_worker + run T2–T5 + Step 7-B integration tests | PKG-MONTY-TESTS | DONE | 2026-11-01 | 2026-11-03 | none |
| TASK-021 | Cover remaining seeded Tool-calling PCs + BUGFIX dependency graph | PKG-REMAINING-PAIRS | DONE | 2026-11-02 | 2026-11-02 | none |
| TASK-022 | Re-run T2–T5 integration tests after dependency-graph bugfix | PKG-MONTY-RETEST | DONE | 2026-11-02 | 2026-11-03 | none — all 6 tests pass (71d5c4f49) |
| TASK-023 | bootstrap_validator_approval.rs: Step 8 pure-component-approval/1 for 8 validator PCs | PKG-VALIDATOR-STEP8 | DONE | 2026-11-02 | 2026-11-03 | none — validator approval at boot; T5b fix closes Step 6 |

<!-- Append rows as tasks are created/completed -->
