# Umsetzung der Markdown-Korrekturbefunde — 26. November 2026

Die 190 nach der Gegenprüfung verbleibenden Befunde wurden in der Reihenfolge
F01–F192 bearbeitet. F81 und F88 waren zurückgenommen und wurden nicht umgesetzt.
Der Bericht dokumentiert **Korrekturen an Dokumentation, Anweisungen und
Promptvorlagen**, keine Implementierung der darin beschriebenen offenen
Produkteigenschaften und keine Aktivierung installierter Komponenten.

Die ursprüngliche Inventur umfasste 1.104 Markdown-Dateien außerhalb von `target`.
Diese Zahl ist die historische Grundgesamtheit, keine neue Zählung dieses
geänderten Checkouts. Der [Bericht vom 16. November](../update_architecture_v3_at_bob1.md)
bleibt als damaliger Zwischenstand erhalten; dessen Pause-/Offen-Angaben gelten
nicht als Status dieser Umsetzung.

## Ausführung und Grenzen

- Alle 190 Positionen wurden einzeln und seriell protokolliert. Vorhandene,
  unveränderte Ergebnisse der zwei fachlichen Gegenprüfungen wurden durch einen
  erneuten SHA-256-Abgleich sämtlicher dort erfasster Quellen abgesichert.
- Fehlerhafte aktuelle Anweisungen und konkrete Beispiele wurden korrigiert.
  Historische Pläne erhielten konkrete Errata, Geltungsgrenzen und Nachfolger;
  historische Tests, Originalresultate und alte Formatbytes wurden nicht in neue
  Abnahmen umgedeutet. Es wurden keine Dateien verschoben oder gelöscht.
- Eingefrorene Monty-/Vendor-/Dependencyoriginale blieben erhalten. Ihre
  sachlichen Errata stehen im jeweiligen konsumierenden BrassClaw-Dokument.
  Die 61 Dateien des Monty-Referenzmanifests stimmen weiterhin mit ihren Hashes
  überein; 22 ausdrücklich betroffene eingefrorene/Dependencydateien sind
  unverändert. Ein neues qualifiziertes Upstream-Paket wurde nicht vorgetäuscht.
- Offene Runtime-, Approval-, Recovery-, Provider- und Plattformarbeit bleibt
  beim bestehenden Owner. Ein dokumentierter Callable, Schema- oder Adaptername
  schafft weder eine API noch einen aktivierten Workflow.
- Bereits unversionierte Inhalte, insbesondere `.bob/skills/`, `path_to_V3.50.md`,
  `speedup.md` und `speedup2.md`, wurden nur im betroffenen Umfang bearbeitet.
  **speedup2.md bleibt ausdrücklich lokal und darf nicht nach main.** Bis zum
  dokumentarischen Zwischenstand wurden keine Git-Schreibaktionen
  ausgeführt. Der nachfolgende Veröffentlichungsauftrag und seine Abnahme sind
  im ergänzenden Bericht dokumentiert.

## Prüfungen

- Serialität/Vollständigkeit: **190/190**, keine doppelten IDs; F81/F88 ausgeschlossen.
- **382 vorhandene Dateien** im Befundumfang verändert; dieser neue
  Umsetzungsbericht und der Nachfolgerverweis im alten Bericht kommen hinzu.
- **437 neu eingeführte lokale Linkziele** geprüft, kein fehlendes Ziel.
  Das ist eine Zielpfadprüfung, keine pauschale Prüfung sämtlicher historischer
  Links, URL-Verfügbarkeit oder aller Markdown-Anker.
- **11 geänderte SKILL.md** bestehen den vorhandenen `quick_validate.py`;
  ihre YAML-Metadaten blieben unverändert.
- **7 Fälle** des korrigierten reinen Filterbeispiels geprüft: leere Liste,
  Teilstring, typstrikte Gleichheit und ungültige Eingaben. Dies sind
  Python-Beispiellogikprüfungen, keine Monty-/Produktabnahme.
- **4 Gmail-/Calendar-Prompts** mit tatsächlichen Input-/Outputschemas und
  Forwarding-Handlern abgeglichen. Es wurden keine Nachrichten gesendet,
  Entwürfe angelegt oder Kalender-/Providerzugriffe durchgeführt.
- `git diff --check` bestanden.

**Kompilierte Abnahme nachgeholt:** Die anfängliche Plattensperre wurde durch
hashgeprüfte Auslagerung eines inaktiven Caches unter Beachtung der Retention
aufgelöst. Der [ergänzende Abnahmebericht](2026-11-26-markdown-audit-compiled-acceptance.md)
dokumentiert erfolgreiche Builds, 63 erfolgreiche Tests, den strengen
Bibliotheks-Lint, den gezielt behobenen Bootstrap-Abhängigkeitsfehler und die
Original-Fixtures. 93 geänderte Pfade sind gemäß CI-Inventur eingebettete
Release-/Seed-Eingaben; ihre betroffenen Verträge wurden im dort genannten
Umfang geprüft. Eine allgemeine Produktions- oder vollständige v3-Freigabe
wird daraus nicht abgeleitet.

Unverändert abgeschlossene Einzelprüfung ohne neue Dateiänderung: F24.
F95 wurde mit F04, F98 mit F10 und F151 mit F16 konsolidiert; daraus entstanden
keine zusätzlichen Architekturservices oder künstlich gezählten Runtimefixes.

## Einzelpositionen in Ausführungsreihenfolge

Die Pfade sind lokale Reviewziele; unversionierte/ignorierte Ziele sind dadurch
nicht automatisch auf GitHub verfügbar. „Umgesetzt“ bezeichnet die beschriebene
Dokumentkorrektur bzw. die überprüfte historische Einordnung.

### F01 — Tool-Scaffolding beginnt mit der falschen Architekturentscheidung

Recipe/reuse comes before lane selection; removed hypothetical handler/registration template and unsupported stdio setup.

Dateien: [.claude/commands/add-tool.md](../../.claude/commands/add-tool.md), [.bob/skills/add-tool/SKILL.md](../../.bob/skills/add-tool/SKILL.md), [docs/extensions/building-a-tool.md](../extensions/building-a-tool.md), [crates/Architecture.md](../../crates/Architecture.md), [docs/brassclaw-architecture.md](../brassclaw-architecture.md).

### F02 — Legacy-Leases und Invocation-Approval stehen als allgemeine Zukunftsregel

Separated legacy lease contracts from current v3 global policy in each affected guide.

Dateien: [.claude/rules/tools.md](../../.claude/rules/tools.md), [docs/reborn/contracts/kernel-boundary.md](../reborn/contracts/kernel-boundary.md), [docs/reborn/contracts/capability-access.md](../reborn/contracts/capability-access.md), [docs/reborn/contracts/approvals.md](../reborn/contracts/approvals.md), [docs/plans/2026-05-26-gsuite-oauth-backend-plan.md](../plans/2026-05-26-gsuite-oauth-backend-plan.md), [docs/reborn/contracts/processes.md](../reborn/contracts/processes.md), [docs/reborn/contracts/runtime-profiles.md](../reborn/contracts/runtime-profiles.md), [docs/reborn/contracts/lightweight-agent-loop.md](../reborn/contracts/lightweight-agent-loop.md), [docs/reborn/contracts/triggers.md](../reborn/contracts/triggers.md), [docs/reborn/2026-04-25-current-architecture-map.md](../reborn/2026-04-25-current-architecture-map.md), [docs/reborn/2026-04-27-product-manager-architecture-guide.md](../reborn/2026-04-27-product-manager-architecture-guide.md), [docs/extensions/building-a-tool.md](../extensions/building-a-tool.md), [crates/Architecture.md](../../crates/Architecture.md), [docs/brassclaw-architecture.md](../brassclaw-architecture.md).

### F03 — Altes Koordinationsprotokoll erscheint weiterhin ausführbar

Retired protocol locally at every entry without deleting historical task/test evidence.

Dateien: [docs/orchestration/PROTOCOL.md](../orchestration/PROTOCOL.md), [docs/orchestration/INBOX.md](../orchestration/INBOX.md), [docs/orchestration/OUTBOX.md](../orchestration/OUTBOX.md), [docs/orchestration/TASKS.md](../orchestration/TASKS.md), [tests/monty_control/README.md](../../tests/monty_control/README.md).

### F04 — Reborn-Einstiegsseite enthält überholte Backend- und Autoritätsregeln

Replaced obsolete branch/future-contract/libSQL entry map and removed missing LIVE_TESTING links.

Dateien: [docs/reborn/README.md](../reborn/README.md).

### F05 — Historisch gekennzeichneter Orchestrator-Haupttext bleibt für isolierte Auszüge missverständlich

Marked legacy walkthrough and isolated summaries locally historical.

Dateien: [docs/agents-v3/13-orchestrator-default-py.md](../agents-v3/13-orchestrator-default-py.md).

### F06 — Retrieval-Guide vermischt historische TierZero-Brücke mit aktueller globaler Monty-Verdrahtung

Corrected bridge identity while preserving the distinct legacy Engine VM/RamSource scope.

Dateien: [docs/agents-v3/11-retrieval-system.md](../agents-v3/11-retrieval-system.md).

### F07 — Katalogstatus nennt V076 als nächste Migration und Scaffold als zukünftige Zielstruktur

Removed permanent next-migration instruction and superseded future Scaffold-table target.

Dateien: [docs/agents-v3/15-component-catalog.md](../agents-v3/15-component-catalog.md).

### F08 — Architektur- und Vertragsrangfolge ist für ein schwächeres Modell nicht eindeutig

Made authority precedence explicit without treating a subsystem diagram as the full architecture.

Dateien: [crates/Architecture.md](../../crates/Architecture.md), [docs/reborn/contracts/AGENTS.md](../reborn/contracts/AGENTS.md), [docs/agents-v3/16-kernel-composition.md](../agents-v3/16-kernel-composition.md).

### F09 — Behauptete mechanische Enforcement ist in den untersuchten Hooks nicht belegt

Removed unsupported pre-commit enforcement claims.

Dateien: [.claude/rules/architecture.md](../../.claude/rules/architecture.md).

### F10 — Contributor-Anleitung verlangt eine nicht vorhandene Paritätsdatei

Replaced missing parity-file obligations and scoped the integration-feature example.

Dateien: [CONTRIBUTING.md](../../CONTRIBUTING.md).

### F11 — Acht Bob-Skills enthalten durch die Verzeichnistiefe defekte Policy-/Testing-Links

Repaired policy/testing links at the actual Bob skill directory depth.

Dateien: [.bob/skills/add-sse-event/SKILL.md](../../.bob/skills/add-sse-event/SKILL.md), [.bob/skills/add-tool/SKILL.md](../../.bob/skills/add-tool/SKILL.md), [.bob/skills/fix-issue/SKILL.md](../../.bob/skills/fix-issue/SKILL.md), [.bob/skills/pr-shepherd/SKILL.md](../../.bob/skills/pr-shepherd/SKILL.md), [.bob/skills/respond-pr/SKILL.md](../../.bob/skills/respond-pr/SKILL.md), [.bob/skills/review-crate/SKILL.md](../../.bob/skills/review-crate/SKILL.md), [.bob/skills/review-pr/SKILL.md](../../.bob/skills/review-pr/SKILL.md), [.bob/skills/ship/SKILL.md](../../.bob/skills/ship/SKILL.md).

### F12 — Wieder vorhandene Bob-Einstiegspunkte brauchen einen geklärten aktuellen Status

Clarified historical removal versus later local working entries.

Dateien: [archive/bob-skills/README.md](../../archive/bob-skills/README.md), [.bob/skills/triage-issues/SKILL.md](../../.bob/skills/triage-issues/SKILL.md).

### F13 — Smart-Routing-Spezifikation liegt doppelt mit identischen Bytes vor

Consolidated the identical draft into a redirect and limited Implemented to actual source scope.

Dateien: [docs/drafts/smart-routing-spec.md](../drafts/smart-routing-spec.md), [docs/internal/smart-routing-spec.md](../internal/smart-routing-spec.md).

### F14 — Offener Persistenzplan beschreibt bereits ersetzte Frontend-Stubs

Retired obsolete frontend-stub premise without inventing full backend completion.

Dateien: [.claude/plans/plan_agent_config_persistence.md](../../.claude/plans/plan_agent_config_persistence.md).

### F15 — Readiness-Subplan fordert eine Enumvariante, die bereits existiert

Recorded implemented enum/factory scope instead of reimplementing it.

Dateien: [docs/agents-v3/subplan_stub_3856_production_readiness_state.md](../agents-v3/subplan_stub_3856_production_readiness_state.md).

### F16 — Latest-Handoff ist gegenüber aktueller Policy und Paketboard überholt

Separated current entry from the preserved multi-date operational journal.

Dateien: [docs/development-handoff.md](../development-handoff.md).

### F17 — Wiederholte Bindungstexte erhöhen Drift und Kontextkosten

Made canonical ownership and necessary embedded-reference duplication explicit.

Dateien: [AGENTS.md](../../AGENTS.md), [CLAUDE.md](../../CLAUDE.md), [README.md](../../README.md), [docs/development-policy.md](../development-policy.md).

### F18 — Historische Monty-Istbeschreibung steht noch mitten im aktiven Plan

Dated the old Monty upgrade prerequisite and linked actual vendor/status owners.

Dateien: [simplified_v3.md](../../simplified_v3.md).

### F19 — MCP-Regel accepts no Python ist unnötig weit formuliert

Limited MCP exclusion to executable payloads while preserving declared source data.

Dateien: [README.md](../../README.md), [.claude/rules/skills.md](../../.claude/rules/skills.md), [docs/reborn/contracts/retained-first-party-capability.md](../reborn/contracts/retained-first-party-capability.md), [docs/reborn/contracts/retained-component-inputs.md](../reborn/contracts/retained-component-inputs.md), [scripts/prefix/sempai-monty-compatibility.md](../../scripts/prefix/sempai-monty-compatibility.md), [crates/brassclaw_reborn_composition/CLAUDE.md](../../crates/brassclaw_reborn_composition/CLAUDE.md), [scripts/prefix/sempai-authoring-reference.md](../../scripts/prefix/sempai-authoring-reference.md).

### F20 — Früherer Scope-Refactoringplan beschreibt Tenant-/Lease-Modell als unveränderliches Ziel

Removed zero-risk claim and bounded old scope/lease goals.

Dateien: [docs/agents-v3/scope_project_path_audit_plan.md](../agents-v3/scope_project_path_audit_plan.md).

### F21 — Dateipfadbeispiel in Kleinschreibungsregel braucht eine Vertragsbegrenzung

Bounded lowercase normalization to actually case-insensitive contracts.

Dateien: [.claude/rules/review-discipline.md](../../.claude/rules/review-discipline.md).

### F22 — Installation wird in der Belegregel fälschlich mit Aktivierung gleichgesetzt

Separated installation from activation and removed invented result-field requirement.

Dateien: [.claude/rules/tool-evidence.md](../../.claude/rules/tool-evidence.md).

### F23 — Persist-then-reload-Regel lässt Versionskonflikte und Originalcustody offen

Replaced unsafe generic snapshot rollback with owning revision/reconciliation contract.

Dateien: [.claude/rules/error-handling.md](../../.claude/rules/error-handling.md).

### F24 — Historisch gekennzeichnete Pläne sind optionale Archivkandidaten

Kept already explicit COMPLETE/Retired/superseded histories in place; no mandatory archival move justified.

Dateien: [.claude/plans/b3-remove-composition-profile.md](../../.claude/plans/b3-remove-composition-profile.md), [docs/development-build-queue.md](../development-build-queue.md), [docs/reborn/contracts/skills-extension.md](../reborn/contracts/skills-extension.md), [docs/agents-v3/subplan_P1_skill_migration.md](../agents-v3/subplan_P1_skill_migration.md).

### F25 — Abgeschlossener Skill-Context-Plan widerspricht sich selbst

Resolved contradictory LIVE/removal scope without restoring retired APIs.

Dateien: [.bob/plans/plan_skill_context_removal.md](../../.bob/plans/plan_skill_context_removal.md).

### F26 — Offener VFS-Altplan würde noch benötigte Message-Auflösung entfernen

Retired unsafe resolver-removal and empty-success instructions.

Dateien: [.bob/plans/plan_vfs_skills_removal.md](../../.bob/plans/plan_vfs_skills_removal.md).

### F27 — Aktiver Trace-Einstieg zeichnet die entfernte default.py-Action-Ausführung

Replaced obsolete trace graph and guessed symbols with real source entrypoints.

Dateien: [.claude/commands/trace.md](../../.claude/commands/trace.md), [.bob/skills/trace/SKILL.md](../../.bob/skills/trace/SKILL.md).

### F28 — PR-Inventur ist auf 100 Ergebnisse begrenzt und CI-Zustände werden unvollständig klassifiziert

Removed capped inventory and lossy CI/review classification in both entrypoints.

Dateien: [.claude/commands/triage-prs.md](../../.claude/commands/triage-prs.md), [.bob/skills/triage-prs/SKILL.md](../../.bob/skills/triage-prs/SKILL.md).

### F29 — Reviewguide empfiehlt fehlerverbergende Ersatzmuster

Scoped crate review and removed error-hiding/default severity recipes.

Dateien: [.claude/commands/review-crate.md](../../.claude/commands/review-crate.md), [.bob/skills/review-crate/SKILL.md](../../.bob/skills/review-crate/SKILL.md).

### F30 — Unbedingte Parallelisierungsanweisung widerspricht dem aktuellen Arbeitsmodus

Removed unconditional Task/Agent delegation while distinguishing independent tool reads.

Dateien: [.bob/skills/review-crate/SKILL.md](../../.bob/skills/review-crate/SKILL.md), [.claude/commands/review-crate.md](../../.claude/commands/review-crate.md), [.bob/skills/pr-shepherd/SKILL.md](../../.bob/skills/pr-shepherd/SKILL.md), [.claude/commands/pr-shepherd.md](../../.claude/commands/pr-shepherd.md), [.bob/skills/triage-prs/SKILL.md](../../.bob/skills/triage-prs/SKILL.md), [.claude/commands/triage-prs.md](../../.claude/commands/triage-prs.md).

### F31 — SSE-Scaffold erzwingt Engine-Event auch für fremde Eventowner und zeigt falsche Assetpfade

Selected event owner before Engine scaffold and repaired frontend asset paths.

Dateien: [.claude/commands/add-sse-event.md](../../.claude/commands/add-sse-event.md), [.bob/skills/add-sse-event/SKILL.md](../../.bob/skills/add-sse-event/SKILL.md).

### F32 — Issue-/PR-Workflows verlieren den ausdrücklich genannten Repositorykontext

Retained URL repository identity and removed first-PR selection.

Dateien: [.claude/commands/fix-issue.md](../../.claude/commands/fix-issue.md), [.bob/skills/fix-issue/SKILL.md](../../.bob/skills/fix-issue/SKILL.md), [.claude/commands/review-pr.md](../../.claude/commands/review-pr.md), [.bob/skills/review-pr/SKILL.md](../../.bob/skills/review-pr/SKILL.md), [.claude/commands/respond-pr.md](../../.claude/commands/respond-pr.md), [.bob/skills/respond-pr/SKILL.md](../../.bob/skills/respond-pr/SKILL.md).

### F33 — PR-Template verlangt pauschale Prüfungen und nennt einen mutierenden Reviewworkflow

Replaced blanket builds/fix-skill checkbox with claim-based validation reporting.

Dateien: [.github/pull_request_template.md](../../.github/pull_request_template.md).

### F34 — Explizit superseded Profilentwurf enthält zusätzlich technisch falsche Testanweisungen

Documented concrete grep/cfg errors in the already historical draft.

Dateien: [.bob/plans/remove-user-profiles-plan.md](../../.bob/plans/remove-user-profiles-plan.md).

### F35 — Historischer Tier2-Plan enthält zu grobe Cachebereinigung und alte Scoped-Lease-Ziele

Retired threshold-driven full clean and old scoped-lease worklist.

Dateien: [.bob/tmp/scope_project_path_tier2_plan.md](../../.bob/tmp/scope_project_path_tier2_plan.md).

### F36 — Abgeschlossener Runtimeplan könnte historische Zwischenentwürfe deutlicher abgrenzen

Made completed plan steps explicitly historical without inventing additional work.

Dateien: [.claude/plans/unified-runtime-plan.md](../../.claude/plans/unified-runtime-plan.md).

### F37 — Pauschales Absolutpfadverbot kollidiert mit den verbindlichen lokalen Buildanweisungen

Added narrow operator/evidence exception to portable-doc path convention.

Dateien: [.claude/rules/doc-hygiene.md](../../.claude/rules/doc-hygiene.md).

### F38 — Fehlertext verspricht eine nicht garantierte automatische Zusammenfassung

Removed unsupported automatic summarization promise.

Dateien: [.claude/rules/error-handling.md](../../.claude/rules/error-handling.md).

### F39 — Die alte v1/v2-Taskakte ist kein aktueller Entwicklungsauftrag

Scoped all63 files of this task archive as cold history without touching other Zenflow work.

Dateien: [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_FILES_FIX_COMPLETE.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_FILES_FIX_COMPLETE.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_INTEGRATION_CHANGES_SPEC.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_INTEGRATION_CHANGES_SPEC.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_INTEGRATION_IMPLEMENTATION_PLAN.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_INTEGRATION_IMPLEMENTATION_PLAN.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_INTEGRATION_STATUS_AND_NEXT_STEPS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_INTEGRATION_STATUS_AND_NEXT_STEPS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_LAYER_ANALYSIS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_LAYER_ANALYSIS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_LAYER_V2_INTEGRATION_PLAN.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_LAYER_V2_INTEGRATION_PLAN.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_V2_IMPLEMENTATION_STEPS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_V2_IMPLEMENTATION_STEPS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/CODE_REVIEW_COMPLETE.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/CODE_REVIEW_COMPLETE.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/COMPILATION_FIXES_COMPLETE.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/COMPILATION_FIXES_COMPLETE.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/CORRECTED_BRIDGE_APPROACH.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/CORRECTED_BRIDGE_APPROACH.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/DATABASE_INTEGRATION_COMPLETE.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/DATABASE_INTEGRATION_COMPLETE.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/DEPLOYMENT_AND_TESTING_GUIDE.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/DEPLOYMENT_AND_TESTING_GUIDE.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/DISPATCHER_IMPLEMENTATION_SUMMARY.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/DISPATCHER_IMPLEMENTATION_SUMMARY.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/LLM_CONFIGURATION_GUIDE.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/LLM_CONFIGURATION_GUIDE.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/NEXT_STEPS_AND_RECOMMENDATIONS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/NEXT_STEPS_AND_RECOMMENDATIONS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/P0.1_COMPLETION_REPORT.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/P0.1_COMPLETION_REPORT.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/P0.2_COMPLETION_REPORT.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/P0.2_COMPLETION_REPORT.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/P0.2_P0.3_FINAL_COMPLETION_REPORT.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/P0.2_P0.3_FINAL_COMPLETION_REPORT.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/P0.3_COMPLETION_REPORT.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/P0.3_COMPLETION_REPORT.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/P0.3_PHASE1_ANALYSIS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/P0.3_PHASE1_ANALYSIS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/P0.3_TASK_SPECIFICATION.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/P0.3_TASK_SPECIFICATION.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/PHASE_11B_FIX_PLAN.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/PHASE_11B_FIX_PLAN.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/PHASE_11B_ROLLBACK_ANALYSIS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/PHASE_11B_ROLLBACK_ANALYSIS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/PHASE_11B_STATUS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/PHASE_11B_STATUS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/PHASE_11B_SYSTEMATIC_FIX_PLAN.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/PHASE_11B_SYSTEMATIC_FIX_PLAN.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/PHASE_11_COMPLETION_SUMMARY.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/PHASE_11_COMPLETION_SUMMARY.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/PHASE_11_COMPREHENSIVE_STATUS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/PHASE_11_COMPREHENSIVE_STATUS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/REBORN_SERVICES_API_EXTENSIONS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/REBORN_SERVICES_API_EXTENSIONS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/SIMPLIFIED_BRIDGE_DESIGN.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/SIMPLIFIED_BRIDGE_DESIGN.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEPS_7_8_FINAL_STATUS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEPS_7_8_FINAL_STATUS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEPS_7_8_PROGRESS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEPS_7_8_PROGRESS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_ANALYSIS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_ANALYSIS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_IMPLEMENTATION_PLAN.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_IMPLEMENTATION_PLAN.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_PHASE_11_PROGRESS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_PHASE_11_PROGRESS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_PHASE_11_STATUS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_PHASE_11_STATUS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_PHASE_5_HANDOFF.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_PHASE_5_HANDOFF.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_PHASE_5_STATUS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_PHASE_5_STATUS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_PHASE_9_STATUS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_10_PHASE_9_STATUS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_12_IMPLEMENTATION_SUMMARY.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_12_IMPLEMENTATION_SUMMARY.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_13_IMPLEMENTATION_SUMMARY.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_13_IMPLEMENTATION_SUMMARY.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_7_8_IMPLEMENTATION_PLAN.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_7_8_IMPLEMENTATION_PLAN.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_4_STATUS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_4_STATUS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_6_COMPLETION_STATUS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_6_COMPLETION_STATUS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_6_SCHEDULER_MIGRATION_PLAN.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_6_SCHEDULER_MIGRATION_PLAN.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_ANALYSIS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_ANALYSIS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_COMPILATION_ERRORS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_COMPILATION_ERRORS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_DEFERRED_COMPONENTS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_DEFERRED_COMPONENTS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_EXECUTION_PLAN.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_EXECUTION_PLAN.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_PROGRESS_SUMMARY.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_PROGRESS_SUMMARY.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_ROUTINE_ENGINE_STRATEGY.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_ROUTINE_ENGINE_STRATEGY.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_SELF_REPAIR_STRATEGY.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_SELF_REPAIR_STRATEGY.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_SUBTASKS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_SUBTASKS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_TEST_FIXES_NEEDED.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/STEP_9_TEST_FIXES_NEEDED.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/TESTING_STATUS_AND_BLOCKERS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/TESTING_STATUS_AND_BLOCKERS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/V2_IMPLEMENTATION_PLAN.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/V2_IMPLEMENTATION_PLAN.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/V2_INTEGRATION_STATUS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/V2_INTEGRATION_STATUS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/V2_MIGRATION_STATUS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/V2_MIGRATION_STATUS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/V2_REBORN_IMPLEMENTATION_CORRECTED.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/V2_REBORN_IMPLEMENTATION_CORRECTED.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/WARNINGS_ANALYSIS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/WARNINGS_ANALYSIS.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/plan.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/plan.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/requirements.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/requirements.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/spec.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/spec.md), [.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_LAYER_V2_INTEGRATION_STATUS.md](../../.zenflow/tasks/a-different-agent-started-the-tr-a9ee/BRIDGE_LAYER_V2_INTEGRATION_STATUS.md).

### F40 — Ältere Subsystemguides beschreiben entfernte Enumvarianten und falsche Fehlerroute

Corrected removed enum and direct error-fallback teaching at each affected entry.

Dateien: [docs/agents-v3/08-actions-system.md](../agents-v3/08-actions-system.md), [docs/agents-v3/11-retrieval-system.md](../agents-v3/11-retrieval-system.md), [docs/agents-v3/subplan_problem_stepH4_of_saved_plan_to_v3.md](../agents-v3/subplan_problem_stepH4_of_saved_plan_to_v3.md), [docs/agents-v3/subplan_problem_stepC5_basic_mode_orchestrator_script_of_saved_plan_to_v3.md](../agents-v3/subplan_problem_stepC5_basic_mode_orchestrator_script_of_saved_plan_to_v3.md), [docs/agents-v3/subplan_problem_stepE0_of_saved_plan_to_v3.md](../agents-v3/subplan_problem_stepE0_of_saved_plan_to_v3.md), [docs/agents-v3/subplan_problem_stepF_of_saved_plan_to_v3.md](../agents-v3/subplan_problem_stepF_of_saved_plan_to_v3.md), [docs/agents-v3/subplan_problem_stepH8_of_saved_plan_to_v3.md](../agents-v3/subplan_problem_stepH8_of_saved_plan_to_v3.md), [docs/agents-v3/subplan_problem_stepH12_of_saved_plan_to_v3.md](../agents-v3/subplan_problem_stepH12_of_saved_plan_to_v3.md), [docs/agents-v3/subplan_problem_stepH12_2_of_saved_plan_to_v3.md](../agents-v3/subplan_problem_stepH12_2_of_saved_plan_to_v3.md).

### F41 — Prefixguides führen gleichzeitig alten und neuen Konstruktionvertrag als aktuell

Unified current construction-selection reference; dated incompatible historical requirements.

Dateien: [docs/agents-v3/10-prefix-base-prompt.md](../agents-v3/10-prefix-base-prompt.md), [docs/agents-v3/17-webui-prefix-tab.md](../agents-v3/17-webui-prefix-tab.md).

### F42 — v3.5-Spezifikation enthält inzwischen abgelöste Skill-/Scaffold-Pflichten

Corrected mandatory Skill Recipe and protected Scaffold clauses, with explicit current approval/install/MCP precedence.

Dateien: [.zenflow/tasks/strictly-follow-the-following-wo-6326/spec.md](../../.zenflow/tasks/strictly-follow-the-following-wo-6326/spec.md).

### F43 — Doc-sync-Teilplan beschreibt Backendpflicht falsch und begründet Rust mit altem Datenpfad

Corrected backend-free pure operations and historical injection rationale without inventing a reverse migration.

Dateien: [docs/agents-v3/subplan_step3_component_db_tool.md](../agents-v3/subplan_step3_component_db_tool.md).

### F44 — Crate-Anweisungen verlangen weiterhin pauschal libSQL-Parität

Removed blanket libSQL parity requirements; retained historical compatibility scope.

Dateien: [crates/brassclaw_approvals/AGENTS.md](../../crates/brassclaw_approvals/AGENTS.md), [crates/brassclaw_architecture/AGENTS.md](../../crates/brassclaw_architecture/AGENTS.md), [crates/brassclaw_capabilities/AGENTS.md](../../crates/brassclaw_capabilities/AGENTS.md), [crates/brassclaw_conversations/CLAUDE.md](../../crates/brassclaw_conversations/CLAUDE.md), [crates/brassclaw_dispatcher/AGENTS.md](../../crates/brassclaw_dispatcher/AGENTS.md), [crates/brassclaw_events/AGENTS.md](../../crates/brassclaw_events/AGENTS.md), [crates/brassclaw_host_api/AGENTS.md](../../crates/brassclaw_host_api/AGENTS.md), [docs/reborn/contracts/migration-compatibility.md](../reborn/contracts/migration-compatibility.md), [docs/reborn/contracts/memory.md](../reborn/contracts/memory.md), [docs/reborn/contracts/triggers.md](../reborn/contracts/triggers.md).

### F45 — Filesystemguide trennt künftigen Encryptiondecorator und heutige Storeverantwortung nicht deutlich genug

Separated future encryption decorator from current SecretsCrypto ownership and actual fabric adoption.

Dateien: [crates/brassclaw_filesystem/CLAUDE.md](../../crates/brassclaw_filesystem/CLAUDE.md), [crates/brassclaw_filesystem/AGENTS.md](../../crates/brassclaw_filesystem/AGENTS.md).

### F46 — LLM-Guide vermischt aktuelle DBauswahl mit entfernten Binaryadaptern und pauschalen Transportangaben

Corrected removed configuration paths and completion-versus-SSE distinction.

Dateien: [crates/brassclaw_llm/CLAUDE.md](../../crates/brassclaw_llm/CLAUDE.md).

### F47 — Produktnahe Gmail-/Calendar-Prompts nennen nicht unterstützte Argumente

Replaced four invalid product prompt argument contracts with actual nested schema/handler inputs and bounded result semantics.

Dateien: [crates/brassclaw_first_party_extensions/assets/gmail/prompts/gmail/reply_to_message.md](../../crates/brassclaw_first_party_extensions/assets/gmail/prompts/gmail/reply_to_message.md), [crates/brassclaw_first_party_extensions/assets/gmail/prompts/gmail/send_message.md](../../crates/brassclaw_first_party_extensions/assets/gmail/prompts/gmail/send_message.md), [crates/brassclaw_first_party_extensions/assets/gmail/prompts/gmail/create_draft.md](../../crates/brassclaw_first_party_extensions/assets/gmail/prompts/gmail/create_draft.md), [crates/brassclaw_first_party_extensions/assets/google-calendar/prompts/google-calendar/find_free_slots.md](../../crates/brassclaw_first_party_extensions/assets/google-calendar/prompts/google-calendar/find_free_slots.md).

### F48 — Mehrere Crateguides nennen entfernte libSQL-Features als heutige Prüfroute

Removed nonexistent backend features and misleading skip/parity commands.

Dateien: [crates/brassclaw_triggers/AGENTS.md](../../crates/brassclaw_triggers/AGENTS.md), [crates/brassclaw_run_state/AGENTS.md](../../crates/brassclaw_run_state/AGENTS.md), [crates/brassclaw_run_state/CLAUDE.md](../../crates/brassclaw_run_state/CLAUDE.md), [crates/brassclaw_reborn_event_store/AGENTS.md](../../crates/brassclaw_reborn_event_store/AGENTS.md), [crates/brassclaw_outbound/AGENTS.md](../../crates/brassclaw_outbound/AGENTS.md).

### F49 — Root-Fuzzanleitung verweist auf fehlenden Testtarget

Replaced missing Root fuzz-target recipe with actual Safety owner and explicit coverage limit.

Dateien: [fuzz/README.md](../../fuzz/README.md).

### F50 — Validatorplan: abgelöste Arbeitsanweisungen stehen weiterhin unmarkiert im Hauptablauf

Marked replaced validator instructions locally at Steps 1/8/9 and inherited prefix rule.

Dateien: [validator_v3.md](../../validator_v3.md).

### F51 — Extension-Guides schließen vorhandene PostgreSQL-Datenhaltung aus

Documented existing extension installation persistence while retaining no-execution/network boundaries.

Dateien: [crates/brassclaw_extensions/AGENTS.md](../../crates/brassclaw_extensions/AGENTS.md), [crates/brassclaw_extensions/CLAUDE.md](../../crates/brassclaw_extensions/CLAUDE.md).

### F52 — Eingebundene CodeAct-Prompts brauchen genaue Interpreter- und Retrygrenzen

Corrected interpreter limits and removed compulsory 2–3 recovery attempts.

Dateien: [crates/brassclaw_engine/prompts/codeact_preamble.md](../../crates/brassclaw_engine/prompts/codeact_preamble.md), [crates/brassclaw_engine/prompts/codeact_postamble.md](../../crates/brassclaw_engine/prompts/codeact_postamble.md).

### F53 — Self-Improvement-Altentwurf verspricht ungeprüfte Aktivierung und Rollback

Retired unsafe mission directives in favor of bounded review proposals, without activation/rollback promises.

Dateien: [crates/brassclaw_engine/prompts/mission_self_improvement.md](../../crates/brassclaw_engine/prompts/mission_self_improvement.md), [crates/brassclaw_engine/prompts/mission_expected_behavior.md](../../crates/brassclaw_engine/prompts/mission_expected_behavior.md).

### F54 — Sempai-Prompt fordert weitergehende Änderungen als der tatsächliche Eingabevertrag erlaubt

Aligned Sempai edits with protected protocol tails/System positions and separated no-change from failure.

Dateien: [crates/brassclaw_engine/prompts/sempai_audit.md](../../crates/brassclaw_engine/prompts/sempai_audit.md).

### F55 — Eingebetteter Defaultprompt erklärt Shell zum universellen Systemwerkzeug

Made default prompt Recipe/reuse-first and removed unqualified platform scan recipes.

Dateien: [crates/brassclaw_reborn_composition/assets/prompts/default-system.md](../../crates/brassclaw_reborn_composition/assets/prompts/default-system.md).

### F56 — CLI-Guide beschreibt entfernte Beta-Feature und falschen Binarynamen

Replaced obsolete beta feature instructions and corrected standalone binary smoke name.

Dateien: [crates/brassclaw_reborn_cli/AGENTS.md](../../crates/brassclaw_reborn_cli/AGENTS.md).

### F57 — PostgreSQL-Guide verwechselt Migrationstracking mit beliebiger Idempotenz

Clarified tracked migrations versus arbitrary SQL replay without altering migrations.

Dateien: [crates/brassclaw_pg/AGENTS.md](../../crates/brassclaw_pg/AGENTS.md).

### F58 — Ingressdokumentation begründet PKCE-Verzicht mit falscher GitHub-Fähigkeitsgrenze

Corrected GitHub capability claim while retaining explicit local PKCE implementation gap.

Dateien: [crates/brassclaw_reborn_webui_ingress/CLAUDE.md](../../crates/brassclaw_reborn_webui_ingress/CLAUDE.md).

### F59 — WebUI-Guide erklärt bereits vorhandene Gatewayverdrahtung für unerledigt

The beta-gated/unmounted gateway introduction below is historical. Composition webui_serve.rs already contains router mounting, bearer authentication, query-token handling and middleware. Use actual route descriptors and Composition tests to establish a changed route; these source paths do not establish deployed or current end-to-end acceptance.

Dateien: [crates/brassclaw_webui_v2/CLAUDE.md](../../crates/brassclaw_webui_v2/CLAUDE.md), [crates/README.md](../../crates/README.md), [crates/AGENTS.md](../../crates/AGENTS.md).

### F60 — Hook-Nachfolgepläne stellen umgesetzte oder entfernte Arbeit als offen dar

Source reconciliation: DenyReasonCode, RouterBackedHookGateRefFactory and the digest stability test already exist. Their presence is partial source evidence, not full product/snapshot acceptance. Installed mode=wasm is rejected by the manifest; do not implement its old execution instructions or introduce v3 invocation-approval leases. Resolve dependency choices from actual Cargo/architecture owners before reusing this historical design.

Dateien: [crates/brassclaw_hooks/CLAUDE.md](../../crates/brassclaw_hooks/CLAUDE.md), [crates/brassclaw_hooks/docs/successors/01-prod-gate-ref-factory.md](../../crates/brassclaw_hooks/docs/successors/01-prod-gate-ref-factory.md), [crates/brassclaw_hooks/docs/successors/06-deny-reason-code.md](../../crates/brassclaw_hooks/docs/successors/06-deny-reason-code.md), [crates/brassclaw_hooks/docs/successors/10-digest-snapshot-pin.md](../../crates/brassclaw_hooks/docs/successors/10-digest-snapshot-pin.md), [crates/brassclaw_hooks/docs/successors/04-event-triggered-hooks.md](../../crates/brassclaw_hooks/docs/successors/04-event-triggered-hooks.md).

### F61 — Hook-Runbook verwechselt Dispatcherlebenszeit und alte Countergrenzen

Poison state belongs to the selected dispatcher instance, not necessarily the whole process; a host rebuild may create a new dispatcher. In-memory predicate bounds are 8192 total entries, 2048 per tenant and 4096 samples. PostgreSQL uses its own persistent backend/reaper semantics. Do not equate the old global-LRU sketch or a new dispatcher with safe task/effect replay; retain attempt/effect custody during supported recovery. Earlier WASM/event/durability status is a dated baseline.

Dateien: [crates/brassclaw_hooks/docs/operator-runbook.md](../../crates/brassclaw_hooks/docs/operator-runbook.md), [crates/brassclaw_hooks/docs/threat-model.md](../../crates/brassclaw_hooks/docs/threat-model.md), [crates/brassclaw_hooks/docs/successors/03-persistent-counter.md](../../crates/brassclaw_hooks/docs/successors/03-persistent-counter.md).

### F62 — Hook-Vergleich vertauscht Failurematrix und überschätzt Identitätsbeweis

Correct failure matrix: Gate and Mutator fail closed; Observer and Effect fail isolated. HookId hashes four length-prefixed identity fields, not executable body bytes: it cannot prove package/artifact integrity. Use real qualified artifact evidence for bytes. Tauri also checks runtime authority/origin/capability scope ([runtime authority](https://tauri.app/security/runtime-authority/)); older install-only comparisons and unsubstantiated exclusivity/CVE claims below must not guide security decisions.

Dateien: [crates/brassclaw_hooks/docs/prior-art.md](../../crates/brassclaw_hooks/docs/prior-art.md), [crates/brassclaw_hooks/docs/threat-model.md](../../crates/brassclaw_hooks/docs/threat-model.md).

### F63 — Root-Agentenguides übertreiben den Umfang des repair-Kommandos

Corrected bounded repair command and removed deleted ActionShortCircuit source index.

Dateien: [AGENTS.md](../../AGENTS.md), [CLAUDE.md](../../CLAUDE.md).

### F64 — Root-Entwicklungsguide verwechselt Intentklassen mit Routingausgängen

Separated input classification from routing outcomes and removed error-to-keyword fallback claim.

Dateien: [CLAUDE.md](../../CLAUDE.md).

### F65 — Root-Entwicklungsguide beschreibt retained reply noch als answer/text-Konflikt

Corrected retained reply export to answer and distinguished legacy text adapter.

Dateien: [CLAUDE.md](../../CLAUDE.md).

### F66 — Abgeschlossenes Taskregister wirkt weiter wie aktiver Validatorauftrag

Closed historical task register. Its boot-qualification results describe that run; they are not a new startup Validator assignment or full present Step-6 acceptance. Since 2026-11-15 canonical shipped validation transfers at installation. Preserve the recorded results; use the current owning plans for remaining work.

Dateien: [docs/orchestration/TASKS.md](../orchestration/TASKS.md).

### F67 — WeCom- und Lifecyclepläne beschreiben entfernte v1-Flächen als aktuell

Historical v1 implementation plan. The referenced WeCom/WASM/skill-FS bridges are removed; do not restore them from these instructions. Historical PR results retain their date and scope. Any remaining capability belongs to the current product/component owner with real adapters and explicit support evidence.

Dateien: [docs/plans/2026-04-01-wecom-channel-plan.md](../plans/2026-04-01-wecom-channel-plan.md), [docs/reborn/2026-05-24-3288-lifecycle-ux-realignment.md](../reborn/2026-05-24-3288-lifecycle-ux-realignment.md).

### F68 — Web-Search-Anleitung beschreibt einen nicht unterstützten Brave-/CLIpfad

Replaced unsupported bilingual Brave/CLI recipes with actual WebAccess owner and support limits.

Dateien: [docs/extensions/web-search.md](../extensions/web-search.md), [docs/zh/extensions/web-search.md](../zh/extensions/web-search.md).

### F69 — Settings-Stubs-Plan verlangt erfundene Tabellen und abgelösten Skill-FS-Fallback

Superseded settings design. Current listing uses reborn_skills filtered by class 10/50, not invented reborn_orchestrators/reborn_scaffolds tables. Class 50 remains historical storage. The former filesystem Skill fallback is retired; do not create a second listing or restore it. Preserve open UX requirements only through the current listing/product owner.

Dateien: [plans/plan_webui_settings_stubs.md](../../plans/plan_webui_settings_stubs.md).

### F70 — Monty-Referenz muss allgemeines locals und Comprehensiontargets unterscheiden

Frozen Monty reference erratum: general locals() exists and obtains vm.locals_dict. This does not establish CPython-compatible visibility of active comprehension target variables; that narrower divergence remains unqualified. Keep the original reference bytes/manifests and distinguish interpreter capability, dynamic execution and the accepted product profile.

Dateien: [scripts/prefix/sempai-monty-compatibility.md](../../scripts/prefix/sempai-monty-compatibility.md).

### F71 — Eingebundener CodeAct-Prompt beschreibt eine alte Regexschnittstelle

Replaced obsolete regex limitations with actual vendored interface and qualification boundary.

Dateien: [crates/brassclaw_engine/prompts/codeact_preamble.md](../../crates/brassclaw_engine/prompts/codeact_preamble.md).

### F72 — Monty-Referenz enthält weiteren widersprüchlichen print-/Modulinventartext

Frozen reference errata: print accepts the supported stdout/stderr streams; it is not unrestricted file output. The actual builtin module registry contains copy and time although the sys metadata inventory omits them. Metadata alone is not a complete availability test. Preserve pinned originals; qualify any product-profile expansion separately.

Dateien: [scripts/prefix/sempai-monty-compatibility.md](../../scripts/prefix/sempai-monty-compatibility.md).

### F73 — Monty-Referenz enthält widersprüchliche Typ- und Dateizustandsangaben

Frozen reference errata: itertools.chain has GenericAlias support in the vendored type implementation. Open files keep heap-backed read buffers and positions while not retaining native OS file handles. “No native handle” must not be read as “no file state.” Preserve original reference bytes and pins.

Dateien: [scripts/prefix/sempai-monty-compatibility.md](../../scripts/prefix/sempai-monty-compatibility.md).

### F74 — object-Verfügbarkeit widerspricht sich in Monty-Referenzen

Frozen reference erratum: object is available as a type, is not directly constructible and provides no class inheritance support here. The old blanket NameError claim is superseded in this consumer. Do not infer the full CPython object model; preserve the frozen originals.

Dateien: [scripts/prefix/sempai-monty-compatibility.md](../../scripts/prefix/sempai-monty-compatibility.md).

### F75 — Historische Workerreuse-Behauptungen benötigen einen gemeinsamen Evidenzvorbehalt

Historical worker reuse is bounded evidence: the 530-file applicability receipt contains no entries for brassclaw_encoding, brassclaw_common, brassclaw_resources or brassclaw_filesystem. Do not claim a complete dependency closure from that list. Preserve the original observed results; fresh later worker acceptance applies only to the cases it actually executed. Consult the 2026-10-26 owner-contract audit and its current-source caveat before reuse.

Dateien: [docs/validation/2026-10-25-prefix-graph-scaling.md](2026-10-25-prefix-graph-scaling.md), [docs/validation/2026-10-25-prefix-captured-selection-and-sources.md](2026-10-25-prefix-captured-selection-and-sources.md), [docs/validation/2026-10-25-k3-task-embedding.md](2026-10-25-k3-task-embedding.md), [docs/validation/2026-10-25-k3-secret-generation-ports.md](2026-10-25-k3-secret-generation-ports.md).

### F76 — Datierter Prefix-Sourceaudit braucht bei heutiger Wiederverwendung einen Nachfolgerverweis

Historical source audit, not a present implementation inventory. Current task_catalogue_binding.rs contains target_prefix and TaskPrefixSource.resolve, with InstalledMontyCatalogue handling selected Some/None bindings. Reconcile current acceptance using those actual owners; this successor does not rewrite the dated observations or certify full serving/cache support.

Dateien: [docs/validation/2026-10-26-prefix-owner-contract-audit.md](2026-10-26-prefix-owner-contract-audit.md).

### F77 — Historische Abnahmebelege in temporären Archiven sind teilweise unerreichbar

Evidence availability caveat: the referenced temporary original/receipt archives were checked separately and remain locally unavailable. Recorded results are historical reports, not currently reverified test execution. Preserve original paths, hashes and result text; do not reconstruct receipts or replace historical hashes. Recover a real original archive before using it as fresh acceptance.

Dateien: [docs/validation/2026-10-28-dcr-preparation-recovery.md](2026-10-28-dcr-preparation-recovery.md), [docs/validation/2026-10-28-google-private-original.md](2026-10-28-google-private-original.md), [docs/validation/2026-10-28-oauth-setup-custody.md](2026-10-28-oauth-setup-custody.md), [docs/validation/2026-10-29-native-auth-wait-lifecycle.md](2026-10-29-native-auth-wait-lifecycle.md), [docs/validation/2026-10-29-oauth-refresh-generation.md](2026-10-29-oauth-refresh-generation.md), [docs/validation/2026-10-29-obligation-cleanup.md](2026-10-29-obligation-cleanup.md), [docs/validation/2026-10-29-original-auth-flow-selection.md](2026-10-29-original-auth-flow-selection.md), [docs/validation/2026-10-29-prefix-final-model-encoding.md](2026-10-29-prefix-final-model-encoding.md), [docs/validation/2026-10-29-prefix-native-acceptance-and-callers.md](2026-10-29-prefix-native-acceptance-and-callers.md), [docs/validation/2026-10-29-retained-credential-services.md](2026-10-29-retained-credential-services.md), [docs/validation/2026-10-29-auth-dispatch-origin.md](2026-10-29-auth-dispatch-origin.md), [docs/validation/2026-10-29-google-caller-contracts.md](2026-10-29-google-caller-contracts.md).

### F78 — Bob-Reparaturchronik tritt als veralteter aktiver Status auf

Historical repair-run chronology, not a current assignment or delegation/build authorization. Preserve original results and limits. The 2026-11-16 operator correction supersedes the old Cargo timeout/120-second reserve instructions: use the current Modal build owner’s provider deadline, without adding an independent Cargo timer or reserve. A successful starter/command receipt is not a completed platform build.

Dateien: [docs/validation/2026-11-03-bob-repair-progress.md](2026-11-03-bob-repair-progress.md), [Repair_bob_1_v3_at_k3.md](../../Repair_bob_1_v3_at_k3.md), [Repair_bob_2_v3_at_k3.md](../../Repair_bob_2_v3_at_k3.md), [Repair_bob_3_v3_at_k3.md](../../Repair_bob_3_v3_at_k3.md), [combined-building_v3_at_bob3.md](../../combined-building_v3_at_bob3.md), [docs/modal-cross-build.md](../modal-cross-build.md).

### F79 — E01-Startupqualifikation ist durch Shipped-Validierungstransfer ersetzt

Superseded startup qualification requirement: exact canonical shipped definitions inherit provisioning validation during installation, first start, restart and upgrade; do not rerun component Q1, behavioral fixtures or installed human Q2. Qualify before shipping. Integrity, persistence, supported binding/loading, migrations and live kernel policy remain technical checks. Authored changes and their supported review-queue recovery retain their own approval requirements; historical E01 results remain unchanged.

Dateien: [docs/validation/2026-11-06-e01-structural-checker-source.md](2026-11-06-e01-structural-checker-source.md), [scripts/prefix/sempai-monty-compatibility.md](../../scripts/prefix/sempai-monty-compatibility.md), [docs/recipe-first-architecture-audit.md](../recipe-first-architecture-audit.md), [docs/mcp-recipe-discovery.md](../mcp-recipe-discovery.md), [docs/reborn/pure-component-review.md](../reborn/pure-component-review.md), [docs/reborn/prefix-source-compiler.md](../reborn/prefix-source-compiler.md), [missing2_v3_at_k3.md](../../missing2_v3_at_k3.md).

### F80 — Alter B2-Handoff beansprucht zurückgezogenes Retained-Selection-/2-Format

Historical B2 handoff: monty-retained-recipe-selection/2 was withdrawn because that format identifier was already reserved. The current successor is /3, parsed by the shared retained-selection owner. Do not rename or convert historical /2 bytes, reinterpret applied migrations or infer resume support from parsing alone.

Dateien: [docs/validation/2026-11-13-b2-02-retained-selection-v2-handoff.md](2026-11-13-b2-02-retained-selection-v2-handoff.md).

### F82 — Recovery-Verträge widersprechen aktuellen terminalen Übergängen

Current state correction: RecoveryRequired is terminal. In the inspected memory store, an expired lease selects Failed, or Cancelled for CancelRequested without native custody, and releases the active lock through expired_lease_terminal_outcome. The older universal lock-retention rule below is superseded for that path. Do not generalize this evidence to every persistence caller or automatically replay uncertain effects.

Dateien: [docs/reborn/contracts/turn-runner.md](../reborn/contracts/turn-runner.md), [docs/reborn/contracts/turn-persistence.md](../reborn/contracts/turn-persistence.md), [docs/reborn/contracts/loop-exit.md](../reborn/contracts/loop-exit.md).

### F83 — Host-Runtime-Vertrag fordert entfernte WASM-/Script-Adapter

Supported RuntimeKind variants are MCP, FirstParty and System. WASM/Script lane instructions below are historical and must not create new adapters or dependencies. The ordinary retained Recipe path uses the supervised global Monty service; process containment has its separate owner. Preserve applicable live network, secret, sandbox and authority constraints through the actual current boundaries.

Dateien: [docs/reborn/contracts/host-runtime.md](../reborn/contracts/host-runtime.md), [docs/reborn/contracts/_contract-freeze-index.md](../reborn/contracts/_contract-freeze-index.md), [docs/reborn/contracts/dispatcher.md](../reborn/contracts/dispatcher.md), [docs/reborn/contracts/host-api.md](../reborn/contracts/host-api.md), [docs/reborn/contracts/network.md](../reborn/contracts/network.md), [docs/reborn/contracts/filesystem.md](../reborn/contracts/filesystem.md), [docs/reborn/contracts/secrets.md](../reborn/contracts/secrets.md), [docs/reborn/contracts/extensions.md](../reborn/contracts/extensions.md).

### F84 — Runnable-Demo verweist auf entfernte Beispiele

Historical demo commands reference removed examples. The existing vertical_slice_contract.rs test is the relevant source entry for its scoped contract; existence is not evidence it ran today. Do not restore old demo runners or report an unexecuted live slice as accepted.

Dateien: [docs/reborn/contracts/live-vertical-slice.md](../reborn/contracts/live-vertical-slice.md).

### F85 — Aktiver Runtime-Auswahlvertrag verlangt Monty-Ablösung durch QuickJS

Superseded runtime alternative: do not replace the current global Monty owner with QuickJS. Current runtime lanes are MCP/FirstParty/System; process containment and retained global task execution remain separate owners. Legacy ParentLoop descriptions apply only to their actual retained consumers, not a second ordinary-v3 workflow loop.

Dateien: [docs/reborn/contracts/runtime-selection.md](../reborn/contracts/runtime-selection.md), [docs/reborn/contracts/runtime-workflows.md](../reborn/contracts/runtime-workflows.md), [docs/reborn/contracts/agent-loop-protocol.md](../reborn/contracts/agent-loop-protocol.md), [docs/reborn/contracts/turns-agent-loop.md](../reborn/contracts/turns-agent-loop.md), [docs/reborn/contracts/runtime-profiles.md](../reborn/contracts/runtime-profiles.md), [docs/reborn/contracts/lightweight-agent-loop.md](../reborn/contracts/lightweight-agent-loop.md).

### F86 — Run-State-Vertrag behauptet entfernte SQL-Builder und atomare Verdrahtung

Current builder correction: the old combined SQL run-state/approval API is removed. The two Filesystem stores write independent records; their shared wiring does not confer combined transaction atomicity. Keep legacy approval consumers separate from the Simplified-v3 cutover; do not introduce a new approval service to satisfy this obsolete claim.

Dateien: [docs/reborn/contracts/run-state.md](../reborn/contracts/run-state.md).

### F87 — Übersetzte READMEs installieren keinen Monty-Worker und nennen alte Voraussetzungen

Removed incomplete application-only manual downloads and synchronized minimum Rust/pairing boundaries.

Dateien: [README.ja.md](../../README.ja.md), [README.ko.md](../../README.ko.md), [README.ru.md](../../README.ru.md), [README.zh-CN.md](../../README.zh-CN.md), [docs/operator-guide.md](../operator-guide.md).

### F89 — Erweiterungsanleitungen verwenden entfernte CLI

Historical CLI setup instructions below are retired: current Reborn commands do not provide registry install, tool auth or secrets set routes. Do not run them or invent replacement names. Use the existing extension/product credential setup owner and actual enabled domain manifest. Available primitives alone do not qualify every domain workflow or authorize an external write. English and Chinese pages share this support limit.

Dateien: [docs/extensions/github.md](../extensions/github.md), [docs/extensions/google/calendar.md](../extensions/google/calendar.md), [docs/extensions/google/docs.md](../extensions/google/docs.md), [docs/extensions/google/drive.md](../extensions/google/drive.md), [docs/extensions/google/gmail.md](../extensions/google/gmail.md), [docs/extensions/google/sheets.md](../extensions/google/sheets.md), [docs/extensions/google/slides.md](../extensions/google/slides.md), [docs/zh/extensions/github.md](../zh/extensions/github.md), [docs/zh/extensions/google/calendar.md](../zh/extensions/google/calendar.md), [docs/zh/extensions/google/docs.md](../zh/extensions/google/docs.md), [docs/zh/extensions/google/drive.md](../zh/extensions/google/drive.md), [docs/zh/extensions/google/gmail.md](../zh/extensions/google/gmail.md), [docs/zh/extensions/google/sheets.md](../zh/extensions/google/sheets.md), [docs/zh/extensions/google/slides.md](../zh/extensions/google/slides.md), [docs/zh/extensions/google-calendar.md](../zh/extensions/google-calendar.md).

### F90 — Google-OAuth-Anleitung verwechselt Browser-Callback mit Serverzugriff

Loopback OAuth correction: the browser follows redirect_uri to its own 127.0.0.1 callback. For a remote listener, establish an authorized SSH local forward from that browser machine to the configured server-loopback callback port. Google does not need a public inbound connection to that callback listener. Keep the port private; allow the actual SSH tunnel instead of opening port 9876 publicly. Old host/account examples are historical, not current login credentials.

Dateien: [docs/extensions/google/oauth-setup.md](../extensions/google/oauth-setup.md), [docs/zh/extensions/google/oauth-setup.md](../zh/extensions/google/oauth-setup.md), [infra/runner/README.md](../../infra/runner/README.md).

### F91 — Lokale Channel-Seiten beschreiben entfernten TUI-/Gateway-Start

Replaced removed TUI/gateway instructions with actual run/serve and exact environment names in both locales.

Dateien: [docs/channels/local.md](../channels/local.md), [docs/zh/channels/local.md](../zh/channels/local.md).

### F92 — Aktive Schnittstellendokumente nennen historische Workerprotokolle als aktuell

Current protocol inventory: global worker protocol 21; utility protocol 5; dump ABI 0xBC05. These are distinct contracts. Historical mismatch/control-protocol tests retain their original version numbers and scope. Install and validate application/worker as an exact pair; a documentation number does not confer cross-version compatibility.

Dateien: [docs/reborn/source-inventory-inspection.md](../reborn/source-inventory-inspection.md), [docs/reborn/post-turn-review-reconciliation.md](../reborn/post-turn-review-reconciliation.md), [tests/monty_control/README.md](../../tests/monty_control/README.md), [vendor/monty-control/BRASSCLAW.md](../../vendor/monty-control/BRASSCLAW.md), [crates/brassclaw_monty_host/README.md](../../crates/brassclaw_monty_host/README.md), [docs/reborn/prefix-source-compiler.md](../reborn/prefix-source-compiler.md).

### F93 — Dispatcher-Vertrag erklärt Adapterfehler pauschal als effektfrei

Effect boundary correction: missing-adapter/pre-routing rejection occurs before dispatch. Once an adapter is entered, a typed error may follow an external effect. Evaluate actual effect/resource evidence, preserve UnknownOutcome and reconcile before any eligible retry. Absence of success is not proof of no effect and never grants whole-Recipe replay.

Dateien: [docs/reborn/contracts/dispatcher.md](../reborn/contracts/dispatcher.md).

### F94 — Event-Vertrag empfiehlt entfernte Sinks und Backendoptionen

Current event ownership: brassclaw_events defines vocabulary, sink traits and parsing helpers; production selection belongs to brassclaw_reborn_event_store. Actual durable filesystem types are FilesystemDurableEventLog/FilesystemDurableAuditLog; RebornEventStoreConfig selects Postgres or SharedPool. Old JSONL/libSQL backend options are removed. JSONL as a data format/parser is not itself forbidden.

Dateien: [docs/reborn/contracts/events.md](../reborn/contracts/events.md), [docs/reborn/contracts/events-projections.md](../reborn/contracts/events-projections.md), [docs/reborn/harness/observability.md](../reborn/harness/observability.md).

### F95 — Ergänzung zu F04: defekter Live-Testing-Link im Reborn-Index

Consolidated missing live-testing navigation with F04 and linked actual check owners.

Dateien: [docs/reborn/README.md](../reborn/README.md), [docs/reborn/contracts/_contract-freeze-index.md](../reborn/contracts/_contract-freeze-index.md).

### F96 — ProductAdapter-/Telegram-Verträge behaupten entfernte Produktionsflags

Historical production flags and v1 handoff are removed; do not recreate them. Current native adapter boundaries use ParsedProductInbound/TrustedInboundContext and separate render/delivery outcomes. Telegram Gate/Auth outcomes are Deferred, not silently dropped. Adapter existence alone does not establish full native product activation or delivery acceptance.

Dateien: [docs/reborn/contracts/product-adapters.md](../reborn/contracts/product-adapters.md), [docs/reborn/contracts/telegram-v2.md](../reborn/contracts/telegram-v2.md).

### F97 — Completed-turn-Vertrag erklärt implementierte Reconciliation noch für zukünftig

Current bounded successor: post-turn-review-reconciliation.md describes implemented native/accounting reconciliation under its strict custody/release conditions, exposed by RECONCILE_POST_TURN_REVIEW. The older future-only observation is superseded for that scope. This is not task resume, review replay or general reconstruction after process loss.

Dateien: [docs/reborn/contracts/completed-turn-sempai-review.md](../reborn/contracts/completed-turn-sempai-review.md).

### F98 — Contributing beschreibt falschen Dev-Setup und alte Skills

Corrected setup effects and removed retired filesystem Skill-authoring pipeline.

Dateien: [CONTRIBUTING.md](../../CONTRIBUTING.md).

### F99 — Trace-Anleitungen verweisen auf entfernte Runner und überschätzen Testrealität

Historical fixture/harness instructions, not ordinary global native acceptance. Current tests/support/reborn/harness.rs uses a scripted LLM gateway and a local recording capability port. The actual replay-gate workflow runs scoped Reborn parity targets, not the removed runner commands below. Existing fixtures may still serve their real consumers; do not equate their presence or scripted replay with current provider/Tool execution.

Dateien: [tests/fixtures/gateway_traces/README.md](../../tests/fixtures/gateway_traces/README.md), [tests/fixtures/llm_traces/README.md](../../tests/fixtures/llm_traces/README.md), [tests/fixtures/llm_traces/bug_bash/README.md](../../tests/fixtures/llm_traces/bug_bash/README.md), [tests/e2e/CLAUDE.md](../../tests/e2e/CLAUDE.md), [tests/e2e/LIVE_TOOL_FAILURES.md](../../tests/e2e/LIVE_TOOL_FAILURES.md), [scripts/live-canary/ACCOUNTS.md](../../scripts/live-canary/ACCOUNTS.md).

### F100 — Playwright-Abschlussbericht erklärt acht fehlgeschlagene Fälle für produktionsreif

Acceptance correction: preserve the reported 3/11 results and eight failures. These results do not establish production readiness, and the reports do not independently prove every failure is test-only. A test --list run discovers cases; it does not execute them. The earlier blanket success/readiness conclusions are withdrawn pending actual passing acceptance.

Dateien: [tests/playwright-agent/FINAL_TEST_RESULTS.md](../../tests/playwright-agent/FINAL_TEST_RESULTS.md), [tests/playwright-agent/AUTH_FIX_COMPLETE.md](../../tests/playwright-agent/AUTH_FIX_COMPLETE.md), [tests/playwright-agent/SETUP_COMPLETE.md](../../tests/playwright-agent/SETUP_COMPLETE.md), [tests/playwright-agent/TEST_RESULTS_PHASE_5.md](../../tests/playwright-agent/TEST_RESULTS_PHASE_5.md), [tests/playwright-agent/TEST_RESULTS_WITH_LLM.md](../../tests/playwright-agent/TEST_RESULTS_WITH_LLM.md).

### F101 — Oniguruma-Syntaxreferenz verwechselt Subexpression-Calls mit Backreferences

Frozen Oniguruma erratum: SUBEXP_CALL enables re-execution of a subexpression, not a captured-text backreference. The upstream RE reference distinguishes subexpression calls (§9) from backreferences (§8). Do not infer Python regex behavior from this flag or modify the vendored reference bytes.

Dateien: [scripts/prefix/sempai-monty-compatibility.md](../../scripts/prefix/sempai-monty-compatibility.md).

### F102 — Playwright-Generatorvorlage enthält ungültigen TypeScript-Callback

Dependency template erratum: the generator callback must be `async ({ page }) => { ... }`; `async { page } =>` is invalid TypeScript. Both installed dependency copies contain the same template error. Keep node_modules originals untouched; apply the corrected syntax in authored tests or qualify an upstream dependency successor.

Dateien: [tests/playwright-agent/README.md](../../tests/playwright-agent/README.md).

### F103 — Playwright-Referenzen enthalten widersprüchliche Anwendungsregeln

Dependency reference errata: serial execution is required for shared mutable session/state; isolated named sessions can run independently where their fixtures allow it. clearPermissions clears permission overrides, not geolocation; reset geolocation explicitly through its supported setter. storageState does not capture an entire browser/session and does not persist sessionStorage automatically. Keep dependency originals unchanged; authored tests must state their isolation and auth-state contract.

Dateien: [tests/playwright-agent/README.md](../../tests/playwright-agent/README.md).

### F104 — Slack-Smoke-Guide empfiehlt entfernten Test und historische WASM-Integration

Historical Slack smoke route: valid run_smoke.py arguments do not prove current native integration. The old slack_auth_integration Rust target is absent and the E2E fixture installs a retired wasm_channel through the former Extension API. Do not run this as a present product acceptance or restore the removed lane.

Dateien: [scripts/slack_smoke/README.md](../../scripts/slack_smoke/README.md).

### F105 — Alter Model-A-Ersatzplan deaktiviert sämtliche Sicherheit bei Matches

The old LOCKED Option 2 instructions that turn all security off or bypass normal MCP ingress are superseded. Every actual dispatch retains live kernel policy, technical constraints and effect custody. MCP commands enter ordinary chat/matching/Recipe execution, never direct executable payload dispatch. Preserve this plan as historical reasoning, not an active security exception.

Dateien: [docs/agents-v3/subplan_problem_stepC_model_a_retirement_of_saved_plan_to_v3.md](../agents-v3/subplan_problem_stepC_model_a_retirement_of_saved_plan_to_v3.md).

### F106 — Historischer Format-Fix erklärt inzwischen vorhandenes str.format weiter für unsupported

Historical language limitation superseded: the vendored interpreter implements str.format. The dated default.py failure remains evidence about that original run, not a universal current language restriction. Availability still requires the selected product profile; do not rewrite frozen interpreter evidence.

Dateien: [docs/agents-v3/subplan_problem_stepG8_str_format_of_saved_plan_to_v3.md](../agents-v3/subplan_problem_stepG8_str_format_of_saved_plan_to_v3.md).

### F107 — Doc-sync-Teilplan beschreibt falsche Deduplikation und widersprüchlichen Status

Current source correction: doc-sync watcher upserts fixed known trigger IDs using DO UPDATE and resets next_run_at. Same-name creation is not guaranteed to be a no-op. Its cron uses five fields, not a seconds field. Reconcile status with doc_sync_watcher.rs; these mechanics do not prove a full activated doc-sync workflow.

Dateien: [docs/agents-v3/subplan_step9_doc_sync_event_wiring.md](../agents-v3/subplan_step9_doc_sync_event_wiring.md), [docs/agents-v3/subplan_phase_p_steps_2_to_11.md](../agents-v3/subplan_phase_p_steps_2_to_11.md).

### F108 — Dynamischer Toolplan erklärt Kompilierungsfehler zum erfolgreichen Skip

Historical test proposal: missing prerequisites mean not executed, while a compilation error is a failure, never a successful skip. Authored Q2 does not disable kernel security. Retain exact implementation artifacts and check current Tool policy before each dispatch; do not use the old dynamic-loading plan as runtime acceptance.

Dateien: [docs/agents-v3/subproblem_stepC3_cdylib_dynamic_loading.md](../agents-v3/subproblem_stepC3_cdylib_dynamic_loading.md).

### F109 — Live-Canary-Index behauptet fehlenden Workflow und übersprungene Lanes als aktiv

Scheduling/coverage correction: the named live-canary workflow is absent; run.sh explicitly skips deterministic/public/persona lanes. A successful skip does not mean the lane executed or is scheduled. replay-gate.yml is a separate scoped CI path. Earlier scheduling/live-acceptance claims below are historical and must not be used as present evidence.

Dateien: [docs/internal/live-canary.md](../internal/live-canary.md), [scripts/live-canary/README.md](../../scripts/live-canary/README.md), [scripts/workflow_canary/README.md](../../scripts/workflow_canary/README.md), [infra/runner/README.md](../../infra/runner/README.md).

### F110 — Agent-browser-Beispiele verlieren Regionsname und fehlgeschlagenen Teststatus

Frozen agent-browser example errata: the leading word-word region regex does not match the shown http-prefixed proxy strings; parse the URL/region according to the actual provider contract instead of silently losing it. Capture the test exit status before recording cleanup and return it afterwards, so echo/record-stop success cannot hide a failed test. Keep dependency bytes unchanged.

Dateien: [tests/browser/README.md](../../tests/browser/README.md).

### F111 — Archivierte Priorisierungsvorlage rechnet ihre eigenen Scores falsch

Frozen prioritization arithmetic erratum: 41/3 = 13.6667, not 8.7. The three ranking scores are 49/2 = 24.5, 44/4 = 11 and 31/8 = 3.875. Preserve the archived SKILL.md original; use these corrected calculations only when explicitly reusing that historical template.

Dateien: [archive/bob-skills/README.md](../../archive/bob-skills/README.md).

### F112 — Archivierter Crossbuild-Guide nennt falsches Ergebnisbinary

Historical crossbuild output correction: the standalone brassclaw_reborn_cli binary is brassclaw-reborn; the root compatibility application remains brassclaw. Current release packaging pairs the selected application with the matching Monty worker and verifies checksums. Do not rename all binaries indiscriminately or install an application-only old artifact.

Dateien: [docs/archive/CROSS_COMPILE_GUIDE.md](../archive/CROSS_COMPILE_GUIDE.md).

### F113 — Canary-Guides stellen Legacy-Harness als aktuelle Frischmaschinenabnahme dar

Historical canary harness, not fresh-machine native acceptance. Its libSQL feature/WASM runtime setup and removed Telegram target are not current execution routes. Python option parsing alone proves neither product support nor a successful real provider/auth/Telegram run. Preserve old results without reactivating those instructions.

Dateien: [scripts/auth_canary/README.md](../../scripts/auth_canary/README.md), [scripts/auth_live_canary/README.md](../../scripts/auth_live_canary/README.md), [scripts/telegram_smoke/README.md](../../scripts/telegram_smoke/README.md).

### F114 — Sempai-Experimentberichte erklären reparierte Proposal-Feldverluste weiterhin für aktuell

Historical Sempai field-loss observation superseded in source: RecipeProposal now retains step_descriptions, variants and dependency_registry through NewPgRecipe and create_and_submit. This is the legacy draft-submission path, not immutable approval/publication. Preserve compiled-v9 input bytes and original experiment results; do not label all remaining native acceptance complete.

Dateien: [scripts/prefix/sempai-accuracy-20261006/README.md](../../scripts/prefix/sempai-accuracy-20261006/README.md), [scripts/prefix/sempai-evaluation-20261006/README.md](../../scripts/prefix/sempai-evaluation-20261006/README.md), [scripts/prefix/sempai-optimization-20261006/README.md](../../scripts/prefix/sempai-optimization-20261006/README.md), [docs/plans/monty.composition.coverage.md](../plans/monty.composition.coverage.md).

### F115 — OSS-Scanner-Plan wartet auf einen bereits geschlossenen Enrollment-PR

Enrollment status correction: the referenced OSS-scanner PR 1095 was marked ready on 2026-10-24 and closed on 2026-10-26 by the maintainer with usage/eligibility questions ([original PR](https://github.com/anthropics/oss-scanner/pull/1095)). It is not an open enrollment waiting step. Closure is not a scan result or evidence of code insecurity; preserve the proposal as historical.

Dateien: [mythbuster.md](../../mythbuster.md).

### F116 — Runneranleitung widerspricht ihrem eigenen Secret-Owner

Secret ownership correction: Railway-injected Google OAuth credentials must be managed/rotated at their actual Railway source, not assumed to be GitHub Secrets. Lane-specific AUTH_LIVE secrets have their separate owner. Runner labels select scheduling; they do not isolate inherited environment secrets to one workflow. This audit does not rotate or expose credentials.

Dateien: [infra/runner/README.md](../../infra/runner/README.md).

### F117 — Prozessvertrag zeigt alte Rootpfade statt tatsächlicher ScopedFilesystem-Aliase

Current path correction: the process filesystem store resolves alias-relative /processes/.../{records,results,outputs} through ScopedFilesystem and its MountView. Older raw-root examples below are historical. Preserve actual scope/mount resolution and retained stored bytes; do not rename old records based on this prose correction.

Dateien: [docs/reborn/contracts/processes.md](../reborn/contracts/processes.md).

### F118 — MCP-Clientvertrag behauptet externes stdio als weitergereichten Transport

External runtime adapter correction: stdio is rejected before client dispatch; supported external transports are HTTP and SSE. The old stdio forwarding instruction is superseded. This boundary does not ban every internal MCP or process protocol; use the actual adapter contract and do not bypass its guard.

Dateien: [docs/reborn/contracts/mcp.md](../reborn/contracts/mcp.md).

### F119 — Outboundvertrag verspricht nicht implementierten Progressfallback

Implemented progress routing returns the live source route directly. An automatic preference/fallback chain for ProgressUpdate is not established by the current resolution engine; earlier fallback prose below is a target gap, not supported behavior. Revalidation must fail accurately rather than invent an alternate destination.

Dateien: [docs/reborn/contracts/communication-delivery-resolution.md](../reborn/contracts/communication-delivery-resolution.md).

### F120 — Memoryvertrag beschreibt ersetzte SQL-Repositories und fehlende AgentId-Unterstützung

Current memory persistence uses Filesystem Entry projections and scopes-v2 path encoding. MemoryDocumentScope::new_with_agent supports AgentId. Former SQL repository names and the claim that AgentId is missing are historical; do not restore old repository APIs or alter stored scope bytes from this correction.

Dateien: [docs/reborn/contracts/memory.md](../reborn/contracts/memory.md).

### F121 — Bob-3-Plan erklärt den bereits eingebauten Refresh-Aufruf weiterhin für fehlend

Source gap resolved: NativeCodexSourceSupplier::session calls prepare_codex_access with the retained namespace/provider/head/api_base/margin before taking the session. The old instruction to add that call is superseded. Its presence alone does not establish a real issuer/refresh end-to-end acceptance.

Dateien: [Repair_bob_3_v3_at_k3.md](../../Repair_bob_3_v3_at_k3.md).

### F122 — Triggervertrag behauptet CLI-Access-Seeding und fehlende endliche Zustände falsch

Current trigger correction: the run command access-seeding helper is permanently a no-op; do not infer Serve behavior from it. CompleteAfterFirstFire and Completed transitions exist. Preserve actual trigger identity/state semantics; the old claim that finite completion is missing is superseded for those implemented transitions.

Dateien: [docs/reborn/contracts/triggers.md](../reborn/contracts/triggers.md).

### F123 — Historische Self-Improvement-Anleitung umgeht heutige Komponentenfreigabe

Historical auto-apply design superseded: new authored component revisions require their Q1, behavioral and human-Q2 review and explicit activation. Running tasks retain their original snapshot. A legacy prompt/memory write, AutoApplyVersion or newest-row lookup is not immutable approval; no automatic activation or rollback is certified here.

Dateien: [docs/internal/self-improvement.md](../internal/self-improvement.md), [docs/plans/2026-03-23-self-improving-engine.md](../plans/2026-03-23-self-improving-engine.md).

### F124 — pgvector-Plan überzeichnet die Versionsprüfung des System-Fallbacks

System pgvector fallback limit: static candidate locations are tried separately from the pg_config-gated branch. The latter checks the reported PostgreSQL major version; finding vector.control/shared-library files does not establish ABI, CPU-architecture or actual load compatibility for every candidate. The original untested-fallback caveat remains; do not claim full system qualification.

Dateien: [docs/agents-v3/subplan_problem_stepE1_pgvector_of_saved_plan_to_v3.md](../agents-v3/subplan_problem_stepE1_pgvector_of_saved_plan_to_v3.md).

### F125 — Scope-Vereinfachungsplan behauptet falsche Sicherheitsvorbedingungen

Source reconciliation: the in-memory backend already supports compare-and-swap; public from_trusted constructors bypass ordinary ID validation. Do not assume either absent CAS or universally validated IDs when planning scope changes. Individual corrected paths are not acceptance of this entire plan; preserve real boundary checks and current callers.

Dateien: [docs/agents-v3/scope_project_path_audit_plan.md](../agents-v3/scope_project_path_audit_plan.md).

### F126 — Aktiver Composition-Guide empfiehlt überholte Fehlerkompensation für Manual Tokens

Corrected manual-token failure recovery to preserve original identity and publication custody.

Dateien: [crates/brassclaw_reborn_composition/CLAUDE.md](../../crates/brassclaw_reborn_composition/CLAUDE.md).

### F127 — Operator-Setup verwendet andere Zustandsidentität und leert beim Upgrade Secrets

Removed destructive upgrade secret-file reset and ambiguous setup/rewrap state identity.

Dateien: [docs/operator-guide.md](../operator-guide.md).

### F128 — CLI-Einstieg nennt falschen Binarynamen, entfernte Befehle und nicht vorhandene Tokenausgabe

Corrected standalone identity, runtime-profile command and nonexistent token output/Skills route.

Dateien: [docs/reborn-binary.md](../reborn-binary.md).

### F129 — Validator-Abschlussplan deutet StructuralObserved fälschlich als vollständige Q1-Freigabe

Q1 evidence correction: the test-only q1_orchestrator helper records StructuralObserved and queue state 1 in its positive path, not full Q1 Passed/state 2. The runtime Validator service has its own bound scope. Do not infer complete semantic/behavioral Q1 or activation from the helper/test name; historical partial results remain partial.

Dateien: [missing3_v3_at_k3.md](../../missing3_v3_at_k3.md), [docs/plans/q1_validation_v3.md](../plans/q1_validation_v3.md).

### F130 — Archivierte Release-Anleitung beschreibt falsche Artefakte und Prüfsummenprüfung

Historical release errata: the actual workflow uses GNU Linux targets, builds the root application and Monty worker as a pair, and identifies prereleases by the release-name hyphen. The published checksum files contain a naked SHA digest, not sha256sum filename records; verify through the actual installer/parser contract. Do not run stale artifact/checksum examples as current release instructions.

Dateien: [docs/archive/CICD_SETUP_DOCUMENTATION.md](../archive/CICD_SETUP_DOCUMENTATION.md).

### F131 — Sempai-Lehrreferenz fixiert die ältere allgemeine Kombinationsevidenz als Ziel

Approval successor: authored A reviews the changed own functional subject; Skill and associated PythonCode share that functional review with separate immutable identities, reusing unchanged approved prerequisites. S retains exact shipped usage evidence before provisioning and transfers it at installation. Older generic authored combination-approval clauses below are historical; existing /1 readers retain their original meaning until the coordinated cutover.

Dateien: [scripts/prefix/sempai-authoring-reference.md](../../scripts/prefix/sempai-authoring-reference.md).

### F132 — L010-Restplan erklärt vorhandenes file_exists weiter für fehlend

L010 source gap resolved: FileExists and the ts-file-exists seed/actual steps exist. The old read_file-based RECIPE_FILE_EXISTS_YAML is still an illustrative legacy example and must not be used as a v3 authoring template. Source existence does not establish every library workflow complete or approved; remaining examples require their exact supported schema/binding review.

Dateien: [missing1_v3_at_k3.md](../../missing1_v3_at_k3.md).

### F133 — Cleanupplan verwechselt Quellenhashes mit aufbewahrtem Quellinhalt

Retention correction: hashes identify bytes but cannot reconstruct uncommitted source. Keep recoverable exact original content and its manifest before deleting any unique source/artifact. A Markdown-reference regex is not a complete machine-consumer/pin analysis. Do not modify historical runners, receipts or full logs retroactively, and do not run this old cleanup plan from its hash-only or citation-only deletion assumptions. No deletion is authorized by this correction.

Dateien: [target_validation_v3_at_k3.md](../../target_validation_v3_at_k3.md).

### F134 — Vendorte Browser-Anleitung ignoriert ihre eigenen Authdateien nicht zuverlässig

Dependency auth-file erratum: *.auth-state.json does not match auth-state.json or my-auth.json. Ignore/protect the exact state files actually written by the chosen session workflow. The packaged auth vault supports --password-stdin; use the actual installed help/contract rather than exposing a password in arguments, logs or output. Keep dependency originals unchanged.

Dateien: [tests/browser/README.md](../../tests/browser/README.md).

### F135 — Electron-Beispiele verwenden im selben Paket ausdrücklich ungültige Tabindizes

Dependency Electron example erratum: agent-browser tab 2 is invalid in this package; select the actual stable tab ID returned by inventory (for example t2 only if inventory returns it). Positional integer indices are rejected. Preserve vendor SKILL.md bytes and apply this correction in the consuming workflow.

Dateien: [tests/browser/README.md](../../tests/browser/README.md).

### F136 — Zentraler Statusindex nennt nicht vorhandene Retentionstabellen

Retention schema correction: the four older conceptual retention table names in the K6 description are not actual SQL tables. Real owners include V101 reborn_component_revisions, V103 brassclaw_monty_tool_invocations and V142 reborn_prefix_generations. V103 initializes attempt_count=1 and does not establish arbitrary replay/recovery support. Durable database identity alone is not a VM-resume or effect-reconciliation guarantee.

Dateien: [docs/implementation-status.md](../implementation-status.md).

### F137 — Paketboard braucht deutlichere historische Abgrenzung alter Reservierungen

Chronology clarification: the two-chat reservations in the 2026-11-13 section are historical. The later leading-chat/development policy supersedes them; they do not authorize new delegation or simultaneous package ownership today. Keep the original dated assignments as evidence, without inventing a new workflow or status schema.

Dateien: [docs/development-package-board.md](../development-package-board.md).

### F138 — Runtime-Limitinventur führt bereits migrierte Auth- und Graphgrenzen noch als fest

Current limit delta: ProductAuth reads acknowledged setup/expiry limits instead of the former fixed 600/300-second constants; captured snapshot graph limits use the retained preparation policy, distinct from legacy_graph limits. Transport/browser deadlines remain separate boundaries. The fixed-value inventory below is historical for those migrated paths; do not create another settings owner.

Dateien: [docs/runtime-limits-audit.md](../runtime-limits-audit.md).

### F139 — Historischer Übergangsplan verwendet falsche SQL-Abwesenheitsprüfung und verdeckt Katalogfehler

Historical SQL/routing errata: tag != ANY(array) is not absence testing; mixed equal/unequal entries make it true. Specify negated membership with explicit NULL semantics. Exclude drafts/unapproved candidates before matching; corruption/errors in the active catalogue remain classified errors. Active selection failures, ambiguity and matching/DB/assembly/Recipe failures require successful repair-queue handoff before reclassifying the query No-Match for Tier 2. No silent exclusion/fallback from active corruption.

Dateien: [.zenflow/tasks/i-want-you-to-make-a-plan-to-fun-80d7/plan.md](../../.zenflow/tasks/i-want-you-to-make-a-plan-to-fun-80d7/plan.md).

### F140 — Übergangsspezifikation verspricht nebenläufige und forensische Garantien ohne ausreichende Grundlage

Historical guarantee correction: two SELECTs at READ COMMITTED can observe different snapshots; use the existing coherent catalogue selection owner rather than claiming consistency from transaction presence alone. Stable UUIDs without exact immutable revisions/artifacts do not preserve forensic bytes. Ambiguity or timeout must not auto-select a candidate; apply the binding successful repair-queue handoff before any error-to-No-Match/Tier-2 route.

Dateien: [.zenflow/tasks/i-want-you-to-make-a-plan-to-fun-80d7/spec.md](../../.zenflow/tasks/i-want-you-to-make-a-plan-to-fun-80d7/spec.md).

### F141 — v2-Konsolidierungsplan vermischt Teilnachweise mit vollständiger Lieferung

Historical delivery boundary: the cited 27 store tests and partial API test do not certify the full learning-mission lifecycle or full v3. Counter updates followed by an independent Wilson-score write are not atomic; a stale score overwrite remains possible without the actual transactional/versioned owner. Preserve dated partial test results, but withdraw full-delivery guarantees from those results.

Dateien: [.zenflow/tasks/the-code-was-heavily-changed-rea-5fa4/plan.md](../../.zenflow/tasks/the-code-was-heavily-changed-rea-5fa4/plan.md).

### F142 — Historischer Local-Plan enthält Klartext-Zugangsdaten und irreführende Token-Garantien

Redacted exposed root login literals and withdrew universal tokenizer guarantees.

Dateien: [.zenflow/tasks/we-need-to-tweak-the-whole-ironc-e17e/plan.md](../../.zenflow/tasks/we-need-to-tweak-the-whole-ironc-e17e/plan.md).

### F143 — Home-v2-Spezifikation verliert pausierte Unteraufgaben und garantiert Budgets ohne wirksame Durchsetzung

Historical Home-v2 design gaps: complete_result discards noncompleted child state instead of preserving a durable child checkpoint; do not claim pause/resume safety. TokenGuard arithmetic alone does not enforce actual content size, and the shown template/cache selection ignores goal. These are limits of the proposed design, not proof of a present product incident. New work must reuse real retained snapshot/effect/resource owners.

Dateien: [.zenflow/tasks/we-need-to-tweak-the-whole-ironc-e17e/spec.md](../../.zenflow/tasks/we-need-to-tweak-the-whole-ironc-e17e/spec.md).

### F144 — Changelog vermischt heutige Verträge mit historisch überholten Aussagen

Corrected two historical audit arithmetic/file-count summaries without rewriting historical contracts.

Dateien: [CHANGELOG.md](../../CHANGELOG.md).

### F145 — Architektur-Mindmap präsentiert historische Übergangsentscheidungen als bindende Gegenwart

Historical transition mindmap. Its ALL-security-off, old engine/Monty and direct fallback goals are superseded by current global Monty execution, typed immutable task selections, current kernel Tool policy and successful repair-queue handoff before error-to-No-Match/Tier-2. Keep dated reasoning as history, not active runtime instructions or a completion certificate.

Dateien: [docs/agents-v3/mindmap_phase_h.md](../agents-v3/mindmap_phase_h.md).

### F146 — Historischer Automationsplan erklärt nicht atomare Ausführung und öffentlichen Konstruktor für vertrauenswürdig

Historical automation design, not authenticated or atomic execution proof. A public trusted-request constructor does not verify its origin/pair. Reading active fire then submitting is not atomic admission, and a newly chosen fire slot is not stable retry identity. Preserve uncertain submission outcomes and actual custody; do not claim exactly-once firing or create a second automation/approval service from this plan.

Dateien: [docs/archive/automations_v3.md](../archive/automations_v3.md).

### F147 — Builtin-Archiv: kanonische Ausführungsbehauptungen, fehlerhafte Helfer und widersprüchliche Inventare

Historical builtin catalogue, not canonical executable templates. The sample ord-based conversion is not UTF-8 encoding, split-based parsing is not general CSV, grep invert is not an implemented schema argument, repr is not safe shell quoting, and path helpers must follow their real contracts. PATCH is not universally idempotent. Step 27 mixes eight net-new primitives with a reused regex alias/definition; distinguish row count and reuse before asserting a new-tool count. Qualify actual typed usages rather than copying these sketches.

Dateien: [docs/archive/builtin_stuff_v3.md](../archive/builtin_stuff_v3.md).

### F148 — Archiv-Gesamtplan vermischt überholte Laufzeitmodelle mit aktuellen Complete-Behauptungen

Historical archived overall plan. Current component guides supersede source interpolation, mutable latest lookup, obsolete Scaffold target/approval and direct error fallback goals. Keep exact old evidence and pins; new work uses typed input data, immutable coherent selections, current A/S/installation transfer and repair-queue contracts. No full present completion is established by old Complete markers.

Dateien: [docs/archive/saved_plan_to_v3.md](../archive/saved_plan_to_v3.md).

### F149 — tomedo-Archivplan exponiert sensible Betriebsdetails und spezifiziert eine nicht unterstützte, nicht wiederaufnehmbare Schreibarchitektur

Non-executable historical proposal. cert_pem_path is not accepted by the actual builtin.http schema/handler; this proves that example invalid, not absence of all mTLS infrastructure. Do not run its direct SQL, disabled host-key checks or interpolated shell/Recipe examples. Existing egress/credential/persistence owners must establish exact supported mTLS and durable effect/deduplication/reconciliation before any reuse; unknown writes are not replayable. Endpoints, identity/test data and clinical/billing heuristics remain unqualified. Access-controlled data cleanup requires its separately scoped instruction; no new adapter/Saga service or professional approval is inferred here.

Dateien: [docs/archive/tomedo_v3.md](../archive/tomedo_v3.md).

### F150 — WhatsApp-Archivplan würde Absender vermischen und Webhooks trotz nicht dauerhafter Verarbeitung endgültig quittieren

Not implementation-ready: isolate conversations/replies by installation and sender wa_id; metadata.phone_number_id identifies the business-number object, not the sender or an E.164 phone string. Process the authenticated batch with stable provider event/payload identities, including status/NoOp events without assuming a wamid. The existing Slack-v0 timestamp verifier is incompatible with Meta sha256=HMAC(body). Use the real ingress/verification owner; durable acceptance must precede 2xx if post-ACK retries are required. Preserve outbound unknown outcomes; neither 2xx alone nor automatic timeout resend establishes exactly-once delivery. No new unsupported constructor/API/secret scope is certified.

Dateien: [docs/archive/whatsapp_v3.md](../archive/whatsapp_v3.md).

### F151 — Aktives Development-Handoff ist ein 8.848-Zeilen-Journal mit widersprüchlichen Live-Anweisungen und flüchtigen Belegen

Consolidated with F16: the handoff body and prior package assignments are historical chronology. Current navigation is the implementation index, development policy and active owning plan; old PIDs, Screen names and cleanup commands are neither current process evidence nor renewed authorization. Preserve original reports without adding a mandatory status schema or separate status service.

Dateien: [docs/development-handoff.md](../development-handoff.md), [docs/implementation-status.md](../implementation-status.md), [docs/development-package-board.md](../development-package-board.md).

### F152 — Ausgegliederter Trace-Commons-Speicherplan bleibt als lokale aktuelle Betriebs- und Schemaquelle stehen

Corrected external repository destination and bounded dated deployment assumptions.

Dateien: [docs/internal/trace-commons-storage.md](../internal/trace-commons-storage.md), [docs/internal/trace-commons.md](../internal/trace-commons.md), [docs/internal/trace-commons-roadmap.md](../internal/trace-commons-roadmap.md).

### F153 — Trace-Commons-Hauptdokument behauptet entfernte Web-/Runtime-Integration und veraltete externe Serveroberflächen als aktuell

Local Trace integration boundary: TraceClientHost is consumed by the CLI, with twelve current command variants. No /api/traces WebUI/native post-turn route is established by those sources. Different brassclaw/ironclaw envelope names alone do not prove incompatibility; verify the exact protocol versions before claiming compatibility or incompatibility. External upstream is TraceCommons/trace-commons.

Dateien: [docs/internal/trace-commons.md](../internal/trace-commons.md).

### F154 — Historische OUTBOX weist elf abgeschlossene oder verworfene Aufgaben weiterhin als ASSIGNED an

Closed historical orchestration snapshot. Stale ASSIGNED/summary counts in OUTBOX do not override terminal TASKS states or authorize new workers. No active worker polling was demonstrated. Current Screen starter/helper and single-leading-chat policy supersede old direct Screen launch/delegation commands; preserve the old messages as dated evidence.

Dateien: [docs/orchestration/OUTBOX.md](../orchestration/OUTBOX.md), [docs/orchestration/TASKS.md](../orchestration/TASKS.md), [docs/orchestration/INBOX.md](../orchestration/INBOX.md), [docs/orchestration/PROTOCOL.md](../orchestration/PROTOCOL.md).

### F155 — Automated-QA-Draft würde eine zweite veraltete und unsichere Testarchitektur neben dem Reborn-E2E-Aufbau erzeugen

Historical QA proposal with an existing successor in tests/e2e/conftest.py and reborn-e2e.yml. Fixture sandbox=false or a test token alone is not proof of unsafe production behavior. Distinguish controlled fixture/substituted capability ports from actual native/global/kernel acceptance; test-file presence or legacy parity alone does not certify the full product path.

Dateien: [docs/plans/2026-02-24-automated-qa.md](../plans/2026-02-24-automated-qa.md).

### F156 — Historischer E2E-Ursprungsplan braucht einen Nachfolgerhinweis

Historical infrastructure proposal. Existing tests/e2e/conftest.py and reborn-e2e.yml provide concrete successor sources, not evidence every original checkbox completed or a known completion date. Do not rerun the old creation queue or mark all tasks DONE merely because files exist; select current checks from the actual changed owner.

Dateien: [docs/plans/2026-02-24-e2e-infrastructure.md](../plans/2026-02-24-e2e-infrastructure.md).

### F157 — Datierter Engine-v2-Plan braucht klare Abgrenzung zur bindenden final-v3-Architektur

Historical engine-v2 architecture, superseded for ordinary v3 by the global Monty/Recipe owner and current live Tool policy. The engine crate also contains current retained support; do not delete it wholesale or restore the old loop as a fallback. The dated plan is not evidence of an active runtime fallback or full current support.

Dateien: [docs/plans/2026-03-20-engine-v2-architecture.md](../plans/2026-03-20-engine-v2-architecture.md), [AGENTS.md](../../AGENTS.md), [docs/implementation-status.md](../implementation-status.md).

### F158 — Nicht implementierter DeFi-Plan wirkt ausführbar, obwohl Missions entfernt und Portfolio in v3 ausdrücklich blockiert ist

Historical unimplemented/deferred portfolio design. Current migration marks Portfolio BLOCKED/DEFERRED and removes the mission/v1-Skill/WASM workflow model. Do not reactivate it from this plan. Any separately commissioned future work must establish actual providers/signing/receipt owners and separate workflows from primitives/effects; this audit supplies no financial, legal, retention or signing qualification.

Dateien: [docs/plans/2026-04-11-defi-portfolio-keeper.md](../plans/2026-04-11-defi-portfolio-keeper.md), [docs/agents-v3/subplan_P1_skill_migration.md](../agents-v3/subplan_P1_skill_migration.md), [docs/agents-v3/subplan_problem_stepH5_obsolescence_of_saved_plan_to_v3.md](../agents-v3/subplan_problem_stepH5_obsolescence_of_saved_plan_to_v3.md).

### F159 — Inline-Gate-Plan wird als implementierte Recovery-Semantik gelesen, obwohl er Restart-Replay, 30-Sekunden-Human-Timeout und unbeschränkte pausierte VMs akzeptiert

Legacy in-process gate ADR only. Keeping a frame in memory prevents some in-process replay but is not durable crash recovery; the old 30-second human wait and restart assumptions do not certify v3 waits. Preserve attempt/dispatch intent, confirmed/unresolved effects, original task snapshot and generation fencing through actual durable custody. No whole-step/Recipe replay or new invocation-approval lease follows from this historical fix.

Dateien: [docs/plans/2026-05-01-codeact-inline-gate-await.md](../plans/2026-05-01-codeact-inline-gate-await.md).

### F160 — Trigger-/Delivery-Plan vermischt nicht existente, implementierte und bereits überholte Zustände zu einer scheinbar aktiven PR-Queue

Historical implementation journal, not an active PR queue. Trigger domain/claims, trusted submit, CLI poller and source tests exist; WebUI handlers include CRUD/state/fire/runs beyond the old read-only milestone. These sources do not prove current browser/provider or external delivery acceptance. Route candidates, target validation, attempts/receipts and actual adapter delivery remain separate owners; do not restart the old branch/PR sequence.

Dateien: [docs/plans/2026-05-29-trigger-loop-delivery-resolution-implementation.md](../plans/2026-05-29-trigger-loop-delivery-resolution-implementation.md), [crates/brassclaw_triggers/AGENTS.md](../../crates/brassclaw_triggers/AGENTS.md), [crates/brassclaw_webui_v2/CLAUDE.md](../../crates/brassclaw_webui_v2/CLAUDE.md).

### F161 — Exact-K3-2 ist zugleich Vertrag, Statusdatenbank und superseded Historie; der eigene §18 widerspricht dem weiterhin imperativen Prefixfrei-Kern

Current reading order: the visible editable Maker/Base/Prefixless construction choice in model-token-limits.md supersedes the old unconditional PrefixFreeWorkflow inheritance for new qualified revisions; integration remains open. Existing accepted jobs/profiles retain their original contracts. Earlier §18 supersession and historical delivery entries do not create two simultaneously valid new-construction rules or prove runtime cutover.

Dateien: [docs/plans/Exact_V3_definition_update_at_K3-2.md](../plans/Exact_V3_definition_update_at_K3-2.md).

### F162 — Abgeschlossener Exact-K3-Dokumentauftrag lehrt noch alte Combination-Approval- und Fehler/Tier-2-Kurzregeln

Completed historical documentation assignment. New work follows authored own-functional A review, exact-usage shipped S evidence/installation transfer and the successful repair-queue handoff override. Unchanged approved prerequisites are reused. Old combination-approval/Tier-2 short rules and unchecked historical boxes do not reopen this assignment or override current guides.

Dateien: [docs/plans/Exact_V3_definition_update_at_K3.md](../plans/Exact_V3_definition_update_at_K3.md).

### F163 — Validation-K3-2 meldet 81 Dispositionen pauschal unerledigt, obwohl W/T-/Scaffold-Dokumente und Class-50-Abweisung teilweise integriert sind

Current partial integration: Workflow/T cardinality contracts and historical class-50 scope are in the component guides; submission source/tests reject new primary class-50 subjects. The older blanket “all 81 dispositions unimplemented” statement is superseded for those delivered scopes. This does not close all 81 positions or certify full validator/activation acceptance.

Dateien: [docs/plans/Exact_validation_definition_upgrade_at_K3-2.md](../plans/Exact_validation_definition_upgrade_at_K3-2.md).

### F164 — Validation-K3 hält gelieferte A/S-Dokumente und gemeinsame Subjects weiterhin für ausstehende private Vorschläge

Current delivery boundary: A/S documents and named shared-subject scopes have integrated BUILD015/018/019 evidence in the status index. They are no longer merely private proposals. Complete Q1/Q2/publication and remaining connected reader/writer work stay separately open; document/source delivery is not activation.

Dateien: [docs/plans/Exact_validation_definition_upgrade_at_K3.md](../plans/Exact_validation_definition_upgrade_at_K3.md).

### F165 — Recipe-Finalisation-Draft nennt alte Source-Substitution und direkte Disambiguation/Tier2-Durchleitung weiterhin v3 final state

Superseded final-state examples: runtime inputs are typed retained data and associated preloaded exports, not Python source substitution. Active ambiguity/errors require successful repair-queue transfer before declaring the query No-Match for Tier 2; no direct disambiguation/error replay. UUID/link caching alone does not establish revision freshness, approval or immutable artifacts. Preserve the draft as historical requirements, not runtime acceptance.

Dateien: [docs/plans/Recipe_Reviewed_v3_plan.md](../plans/Recipe_Reviewed_v3_plan.md).

### F166 — Step6-Auftrag bezeichnet inzwischen ersetzten Receiptcode als uncommitted broken

The “uncommitted broken receipt code” description is historical. Current pg_review_admission_source.rs obtains ValidatorReceiptSubject.observe and receipt_results before both writes, including aggregate and per-step fingerprint checks. Rust permits &Arc<T> to &T deref coercion and self::module paths; those forms alone are not compilation bugs. Do not apply an obsolete patch or infer full Step-6 acceptance from these source facts.

Dateien: [docs/plans/Step6_simplify_V3.md](../plans/Step6_simplify_V3.md).

### F167 — Authoritative Step6-Korrekturkörper lässt Aggregate-Fingerprintprüfung aus

Do not apply the old authoritative correction body: it omits aggregate-fingerprint checking. The current source performs receipt_results/coverage observation before both structural and behavioral persistence. Preserve the proposed patch as historical, superseded by that actual owner; its past design flaw is not evidence of a present source bug or full current validator acceptance.

Dateien: [docs/plans/correction_before_step6_simplify_v3.md](../plans/correction_before_step6_simplify_v3.md).

### F168 — Komponentenanhang enthält falsche Zencoder-Invocations und widersprechende Approval-/Loaderverträge

Fixed six wrong Zencoder invocations and empty-list predicate validation; clarified loader/approval scope.

Dateien: [docs/plans/monty.composition.implementation.md](../plans/monty.composition.implementation.md).

### F169 — Composition-Hauptplan vermischt historische Gates, aktuelle Liefernachweise und widersprüchliche Recipe-/Approvalpflichten

Current successor scope: git fetch writes local objects/refs and is not a read-only Tier-0 operation. A Skill needs no dedicated Recipe; intended MCP exposure uses a separately qualified command Recipe/variant through ordinary chat. Current preload/typed-input, A-own/S-exact/install-transfer and repair-queue rules supersede older body/approval/fallback clauses. Open historical gates are not automatically current or completed.

Dateien: [docs/plans/monty.composition.md](../plans/monty.composition.md).

### F170 — Recipe-Anhang ersetzt mehrere echte Operationen durch Vorbereitung und kopiert ein veraltetes Raw-Source-Ergebnis

Added per-draft missing-operation/type corrections without inventing callable UUIDs or claiming runnable workflows.

Dateien: [docs/plans/monty.composition.recipe-implementation.md](../plans/monty.composition.recipe-implementation.md).

### F171 — Recipe-Coverage endet beim überholten Prefixfree-Nachfolger und enthält konkurrierende Reparaturanweisungen

Current coverage reading: the legacy inventory is 151 identities; later raw-source/patch corrections supersede early isolated ledger instructions. New qualified construction revisions use visible editable Maker/Base/Prefixless selection, current A-own/S-exact/installation transfer and successful repair-queue handoff. Inventory/appendix coverage is not proof every RCP is executable or activated.

Dateien: [docs/plans/monty.composition.recipes.md](../plans/monty.composition.recipes.md).

### F172 — Skill-Recipe-Zuordnungen versprechen Filter und Tail ohne konkrete vollständige Usage-/Datenfolge

Draft usage gaps: SKR017 has no supported invert argument in the basis schema; 018/019 need qualified structured directory results; 020 tail requires its actual line-count/acquisition sequence; 022/023 need separate complete read/list then pure filtering. SKR077 canonicalizes strings only. Proposed export names are explicitly future profiles, not existing callable aliases; qualify exact code, bindings and MCP command/result contracts before exposure.

Dateien: [docs/plans/monty.composition.skill-recipes.md](../plans/monty.composition.skill-recipes.md).

### F173 — Prefix-Ownerplan braucht deutlichere Datums- und Nachfolgergrenzen

Dated owner-plan observations (including the 2026-10-27 toolchain pin) remain historical. Use actual current manifests and acceptance for new work. Screen rules govern long checks; invoking Cargo inside the authorized wrapper does not imply an explicit shell replacement. Existing final-request counter support is separate from open model-design/generation/serving acceptance. Do not turn old step receipts into full present acceptance.

Dateien: [docs/plans/prefix_v3_upgrade.md](../plans/prefix_v3_upgrade.md).

### F174 — Sempai-Accuracy-Plan enthält historische Deploy-/Pause-/Sinkanweisungen ohne klaren heutigen Abschlussstand

Historical experiment instructions are not current deploy/pause authority. 53/60 is below a 54/60 acceptance threshold. The current legacy proposal sink retains structured fields into draft submission; that is not immutable approval/publication. Preserve old run/model/prefix evidence and distinguish later v14–25 checks by their exact source and case scope.

Dateien: [docs/plans/sempai-prefix-accuracy.md](../plans/sempai-prefix-accuracy.md).

### F175 — Sempai-Konvertierungsplan braucht aktuelle Infrastrukturgrenzen und dauerhafte A/S-/Installationsgeltung

Infrastructure/contract boundary: post_turn_request.py enforces the exact strict /1 packet key list without the newly proposed limit fields. A separate final-request counter does not update that packet contract. Native transport acceptance does not certify the full semantic Sempai conversion. New work follows current A/S/install-transfer, visible construction choice and repair-queue rules; retain the historical BUILD014 state as dated.

Dateien: [docs/plans/sempai_v3.5.md](../plans/sempai_v3.5.md).

### F176 — Simplified-Journal trennt aktuellen Vertrag und historische Abnahmen noch nicht ausreichend

Implementation journal, not a single current contract. The V118 acceptance is limited to its recorded local ownership scope and excludes crash recovery; a later blanket “not implemented” is superseded only for that scope. Later K1/K2 acceptance does not close K3 and following gates. Preserve all dated results and use the current owner/index for remaining work; no full v3 completion is claimed.

Dateien: [docs/plans/simplified-v3-implementation.md](../plans/simplified-v3-implementation.md).

### F177 — Zencoder-Plan behauptet kanonische v3-Konformität trotz alter Schemas und fehlender Workflow-Schritte

Historical Zencoder sketches are not canonical v3 JSON or executable workflows. Persisted Recipe fields are knowledge/stepnumber with one component UUID per step; values are typed inputs to pinned preload exports. Read/patch sketches need actual acquisition/dispatch/result steps. External endpoints, JWT lifetime and rate limits remain unverified until tied to the real provider contract; no replacement API or deployment is invented here.

Dateien: [docs/plans/zencoder-extension-plan.md](../plans/zencoder-extension-plan.md).

### F178 — Compaction-Spezifikation ist als pending markiert und enthält widersprüchliche Cut-/Metrikverträge

Compaction design reconciliation: the repeated SystemInferenceRequest DTO sketches must use one actual owner and agreed input_text/max_input_tokens/deadline contract; do not implement both. Define compression ratio consistently as output-token-count divided by input-token-count, with explicit zero-input handling and scaled units. Define cut as an exclusive boundary between messages, preserving required protocol pairs; an inclusive index must first be converted explicitly. Current last_deferred and response usage fields live in crates/brassclaw_turns/src/run_profile/system_inference.rs. The pending header is a dated design state, not current full support evidence.

Dateien: [docs/reborn/2026-05-26-context-compaction.md](../reborn/2026-05-26-context-compaction.md).

### F179 — Subagent-Übersicht vermischt Legacyblocking mit unbewiesener dauerhafter Recovery und überholter Approvalarchitektur

Legacy subagent design overview. Limited in-process/blocking behavior does not establish durable restart recovery, a complete tombstone consumer or new invocation approvals. Keep lineage, current kernel policy, task snapshots and effect custody; use current global-Monty/native owners rather than treating every legacy gap as absent implementation.

Dateien: [docs/reborn/subagent-spawn/README.md](../reborn/subagent-spawn/README.md).

### F180 — Subagent-Phase1 enthält fehlerhafte Scope-/Reservation-/Goalstoreverträge und veralteten Implementierungsstatus

Phase-1 design errata: children_of must correlate exact parent identity while allowing different child thread/TurnScope values. release(delta) with saturating subtraction is not idempotent: repeating it can release another reservation. Preserve a stable reservation/submit identity and unresolved outcome rather than rolling back an unknown submit. Trusted constructors need explicit validated-origin preconditions; these sketch gaps do not prove a present store bug.

Dateien: [docs/reborn/subagent-spawn/phase-1-contracts.md](../reborn/subagent-spawn/phase-1-contracts.md).

### F181 — Subagent-Phase2 enthält unsichere Rollback-/Wake-/Cancelbeispiele und kollidierende Taskdatenverträge

Phase-2 pseudocode is not safe admission/recovery evidence: retain ordinals/nonces across replay and resolve duplicates before side effects/wake. Do not roll back unknown submissions. Cancellation traversal must still reach descendants of terminal nodes and surface actual failures. The two-sided observer/before-block check lacks an atomic handoff: check-false → child completes while parent Running → parent blocks can lose the wake. Reuse an actual qualified custody/wait owner rather than copying this sketch.

Dateien: [docs/reborn/subagent-spawn/phase-2-mechanisms.md](../reborn/subagent-spawn/phase-2-mechanisms.md).

### F182 — Subagent-Phase3 widerspricht eigenen Vorphasen und erklärt Poolsättigung ohne heutige Nachweise für unproblematisch

Phase-3 sketches need one coherent task/profile schema and complete lifecycle ownership across phases. Pool saturation requires actual bounded acceptance, not a prose guarantee. The current completion observer supports Owned and Weak bindings via bind_coordinator_weak; the sketch cycle risk is not proof of a current caller ownership cycle. In-process results remain distinct from durable restart/unknown-effect recovery.

Dateien: [docs/reborn/subagent-spawn/phase-3-integration.md](../reborn/subagent-spawn/phase-3-integration.md).

### F183 — Trace-Credit-Entwurf benötigt klare externe Zuständigkeit und präzise Settlement-/NEAR-Verträge

External settlement proposal only, not current deployment/financial acceptance. A key including amount does not alone prevent charging the same logical event again with a changed amount; require actual logical-event uniqueness and the owning transactional/receipt contract. A public hash does not alone establish anonymity. Verify the external TraceCommons/trace-commons revision and actual NEAR/settlement interfaces before reuse; no new local settlement service is authorized.

Dateien: [docs/superpowers/specs/2026-05-02-trace-credit-settlement-design.md](../superpowers/specs/2026-05-02-trace-credit-settlement-design.md).

### F184 — Trigger-Spec stellt implementierte Primitives als neu dar und überschätzt Slot-/Parallelitätsgarantien

Historical trigger design with existing poller/trusted facade successors. Checking count before admission is not atomic: two pollers seeing two can each admit one and reach four. Define whether the bound is >=, and enforce through the existing reservation owner. Retries need the same persisted fire-slot/event identity, not a newly chosen most-recent slot. Ok is Submitted here, not task completion; retain actual outcome and delivery boundaries.

Dateien: [docs/superpowers/specs/2026-05-21-trigger-loop-design.md](../superpowers/specs/2026-05-21-trigger-loop-design.md).

### F185 — Communication-Design braucht implementierten Status und Auflösung des eigenen Fallbackwiderspruchs

Current resolution engine/services/repositories already implement selected route-candidate behavior. They do not establish target validation, external sending or delivery receipts. The old “no fallback” versus preference-chain matrix is a design contradiction, not an implemented guarantee; live-source ProgressUpdate currently uses the source route directly. Preserve separate current kernel/identity validation rather than resurrecting historical scoped approval leases.

Dateien: [docs/superpowers/specs/2026-05-29-channel-communication-delivery-resolution.md](../superpowers/specs/2026-05-29-channel-communication-delivery-resolution.md).

### F186 — V3.50-Einführungsplan ist präzise, braucht aber aktuellen Routingoverride und kürzeren Normzugang

Norm access: current component guides, development policy and repair-queue override govern this introduction. Exact calls for the E4 read-only gap are prepare_original → reconcile_committed_runtime_locked before the read-only transaction, not a fictional prepare_reconcile. pg_pure_component_approval.rs has record_pure_component_approval under cfg(test) and a separate record_qualified_shipped_approval; do not claim a general production approval writer from the test helper.

Dateien: [path_to_V3.50.md](../../path_to_V3.50.md).

### F187 — V3.51-Plan ist klar begrenzt, aber Routingregel und gemeinsame Matrixownership nachziehen

Share the V3.50 platform-matrix owner: docs/platform-support.json and its derived Markdown are planned outputs, not existing certified OS support. Do not create a competing matrix. Apply current successful repair-queue handoff before error-to-No-Match/Tier-2; keep B1/B2 and actual platform gates within their explicitly scoped owners.

Dateien: [path_to_V3.51.md](../../path_to_V3.51.md).

### F188 — PrefixPlan2 ist bereits als historisch markiert, enthält aber irreführende kanonische und aktuelle Altanweisungen

Already historical Prefix plan. Old canonical/current claims do not override typed preload, exact shipped provenance/validation transfer or current Prefix owners. A source/system label is not provenance; LIMIT 1000 is not complete-library evidence without explicit scope/total count. Do not build another registry or alter historical records from the old sketch.

Dateien: [prefix_plan2.md](../../prefix_plan2.md).

### F189 — Alter Bootplan würde Overrides überschreiben und setzt falsche Sicherheitsgarantien aus Labels und OnceLock voraus

Historical boot proposal, not current implementation instructions. BootedDb proves migrations through its owning pool boundary, not an integrity mutex; OnceLock does not make ignored failures safe. Preserve operator overrides and old pins, never force-update all system-labelled rows. Current repair is limited to ten named seeds with divergent-name confirmation; current component_boot initializes the actual failure_explanation prompt. No missing hypothetical init prompt or blanket startup requalification is inferred.

Dateien: [remove_boot_mode_scripts.md](../../remove_boot_mode_scripts.md).

### F190 — Speedup-Plan braucht Installationstransfer statt erneuter Qualifikation und dauerhafte Ownerreferenzen

SP05 scope clarification: development/release qualification and authored-change tests remain allowed; ordinary installation/start/restart/upgrade transfers exact canonical shipped validation without rerunning component Q1/behavior/human-Q2. Test-support infrastructure alone does not prove a startup conflict. scripts/validation_run and proposed artifact paths remain planned until real files exist. Resolve machine/provider prerequisites from the operator local test environment, not historical IP examples.

Dateien: [speedup.md](../../speedup.md).

### F191 — Speedup2 verlangt ausdrücklich unsichere Artefaktglob-Auswahl und enthält bereits korrigierte oder widersprüchliche Anweisungen

Private local plan: do not commit speedup2.md to main. Current build collection uses Cargo JSON and exact artifact attribution, not newest-mtime globs. rsync -p preserves permissions; omitting -t does not refresh unchanged destination timestamps reliably. cargo test --profile test is supported; --no-run is a separate choice. Fix GC exclusion negation before any deletion; completed.json precedes cleanup and is not process-end evidence. Immutable SQL migrations do not prohibit every compatible binary rollback. Existing integrated source/test fixtures do not certify native-image or Modal/platform acceptance; propagate child errors/return codes through the actual collector.

Dateien: [speedup2.md](../../speedup2.md).

### F192 — Neue Reparatur-Queue-Regel muss in aktiven Routingzusammenfassungen konsistent ankommen

Synchronized active root routing paraphrases with successful repair-queue handoff; preserved old-text override quotes.

Dateien: [AGENTS.md](../../AGENTS.md).

## Nachweisablage

Das serielle Arbeitsledger, die beiden Quellgegenprüfungen, die ursprünglichen
Dateihashes, die Endhashes, die Link-/Skill-/Schema-/Beispielprüfungen und die
Selbstreviewkorrekturen liegen lokal unter
`/private/tmp/brassclaw-markdown-audit-20261116/implementation-20261126/`.
Die Verfügbarkeit dieses temporären Verzeichnisses ist keine dauerhafte
GitHub-Anlage. Dieser Bericht hält alle 190 Dispositionen und ihre Reviewpfade
im Repository fest; er ersetzt keine fehlenden historischen Originalreceipts.
