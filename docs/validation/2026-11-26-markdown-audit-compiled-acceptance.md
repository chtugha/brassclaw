# Kompilierte Markdown-Abnahme — 26. November 2026

Status: **bestanden im unten ausgewiesenen Umfang**. Alle Programme und die
aufgeführten Tests sind tatsächlich ausgeführt; ursprüngliche Fehlerläufe bleiben
mit ihren Originalnachweisen erhalten.

Die Abnahme betrifft die geänderten eingebetteten Referenzen und Promptvorlagen
aus dem [Umsetzungsbericht](2026-11-26-markdown-audit-corrections.md), keine
allgemeine v3-Fertigstellung oder Aktivierung auf installierten Instanzen.

Der vorgesehene Screen-Starter scheiterte vor dem Helferstart an einem nicht
lauschenden Desktop-IPC-Socket. Die Prüfung außerhalb der Sandbox bestätigte
Connection refused. Der Nutzer erlaubte daraufhin ausdrücklich für diesen
Auftrag fortlaufend überwachte Vordergrundprozesse bei offenem Chat. Die
native Cargo-Sperre, der kanonische Zielpfad und die Retentionsregeln bleiben
verbindlich. Keine Queue oder Umgehung der IPC-Zugriffsprüfung wurde eingerichtet.

## Retentionsgerechte Entlastung

Der ausschließlich verschachtelte, nicht aktive Cache unter
`/Users/ollama/brassclaw-target/brassclaw-target/debug/{deps,build,incremental}`
wurde unter der bestehenden nativen Cargo-Sperre nach
`target/cold-cache/20261126-markdown-audit/target/` ausgelagert.
Der aktive Zielpfad bleibt `/Users/ollama/brassclaw-target`.

- 218,561 Dateien, 61,013,765,291 logische Bytes übertragen.
- 61,276,160,000 Bytes nach Speicherstatistik freigegeben; anschließend
  rund 71 GiB auf dem nativen Ziel frei (`df -h`).
- Vorab wurden offene Dateien der ausgewählten Verzeichnisse geprüft. Jede
  reguläre Datei wurde vor und nach dem Kopieren gehasht; erst nach gleicher
  Zielidentität wurde die alte Cachekopie entfernt. Modus und Symlinkziele
  blieben erhalten. Leere Quellverzeichnisse wurden anschließend entfernt.
- Quellen, vorhandene Logs, Receipts, historische Validierungsverzeichnisse,
  deren Programme und der aktive Cache gehörten nicht zur ausgewählten Menge.
- Das Archiv enthält `inventory.json`, `moves.jsonl`, `completed.json`, den
  tatsächlichen Runner und Hinweise zur selektiven Wiederherstellung an den
  ursprünglichen Pfad. Historische Nachweisdateien wurden nicht umgeschrieben.

## Abnahmeumfang und Nachweisort

`target/validation/markdown-audit-20261126-r1/` enthält den tatsächlichen Runner,
`source.json` mit HEAD/Quellhashes/Toolchain/Zielpfad, unveränderte vollständige
Befehlslogs, Rückgabecodes sowie die gesicherten Programme und ihre Hashes.
Die gewählte Toolchain ist `rustc 1.98.1 (48a229cea 2026-09-01)` auf macOS ARM64.
Cargo lief serialisiert über `scripts/local_build.py --jobs 4` mit dem
kanonischen NVMe-Ziel. Build/Tests nutzen die normalen Testprofile; keine
Sicherheitsprüfung, kein Hook und kein erforderlicher Test wurde abgeschaltet.

Die Komponentenprüfung verwendet die aktuellen Composition-Defaults und
`skills-db`; reine Default-Features allein wurden nicht als DB-Pfadnachweis
gezählt. Provideranfragen im ausgewählten Testpfad verwenden dessen deklarierte
Test-Gateways. Eine echte externe Gmail-/Calendar-/LLM-Anfrage oder allgemeine
Plattform-/Providerabnahme ist nicht Gegenstand dieser Prüfung.

## Tatsächliche Fehler und gezielte Korrektur

Der erste Lauf kompilierte Worker, GSuite, Engine und Composition erfolgreich.
57 ausgewählte Tests bestanden. Die vier anschließenden nativen Runtime-Fälle
scheiterten innerhalb der Sandbox bereits beim PostgreSQL-`shmget`. Dieser
Blockadenachweis steht unverändert in r1; er ist kein fachlicher Testerfolg.

Außerhalb der Sandbox bestanden zwei dieser Fälle. Zwei weitere scheiterten
beim Runtime-Aufbau mit `canonical function dependency missing`. Beide privaten
PostgreSQL-Instanzen wurden vom Testowner geordnet beendet; die anschließende
Prozessprüfung fand keine zugehörigen Datenbank- oder Workerprozesse.

Die Quellengegenprüfung zeigte:

1. `validator_function_source.rs::function_source_drafts` referenziert ausdrücklich
   `validator:skill-call-targets`.
2. `validator_components.rs::skill_call_targets_draft` liefert diese bereits
   vorhandene Definition. Ihre beiden Voraussetzungen sind die vorhandenen
   `review-subject-reader`- und `python-pure-calls`-Checker.
3. `builtin_bootstrap.rs::validator_check_drafts` hatte diese Definition nicht
   aufgenommen. `bootstrap_function_workflow.rs::program` lehnt den dadurch
   unvollständigen Graphen korrekt ab.

Die Korrektur ergänzt ausschließlich den vorhandenen Konstruktor in der
kanonischen Liste. Der neue Regressionstest prüft die transitive Vollständigkeit
der Checkergraphen für die tatsächlichen Klassen 1, 2, 3 und 22 gegenüber der
bestehenden Factory; die vom übergeordneten Programm gelieferten Inventory-IDs
sind explizite externe Voraussetzungen. Es wird kein Tool registriert und keine
Approval-, Integritäts- oder Fehlerprüfung umgangen. Die Korrektur und ihre
erneuten Ergebnisse werden in `markdown-audit-20261126-r2` nachgewiesen; r1 bleibt
mit seinen ursprünglichen Logs und Programmen erhalten.

## Endergebnis

| Prüfung | Bestandene Fälle | Nachweis |
| --- | ---: | --- |
| Gmail/Calendar-Kernhandler | 34 | `markdown-audit-20261126-r1/gsuite-core.json` |
| Aufgezeichnete Google-API-Formen | 4 | `markdown-audit-20261126-r1/gsuite-shapes.json` |
| CodeAct-Promptaufbau | 15 | `markdown-audit-20261126-r1/engine-prompt.json` |
| Transitive Checker-Voraussetzungen, Klassen 1/2/3/22 | 1 | `markdown-audit-20261126-r2/checker-closure.json` |
| Eingefrorene Referenzpakete und negative Integritätsfälle | 1 | `markdown-audit-20261126-r2/reference-integrity.json` |
| Defaultprompt-Dateien, Änderungen und Symlinks | 3 | `markdown-audit-20261126-r2/default-prompt-files.json` |
| Native Runtime-Prompt-/Negativfälle mit PostgreSQL | 4 | `markdown-audit-20261126-r2/native-default-prompt.json` |
| Vollständiger nativer Seed-/Referenz-/Modellimportpfad | 1 | `markdown-audit-20261126-r2/native-packaged-sources-with-fixtures.json` |

**63 Tests bestanden, null übersprungene Fälle innerhalb der gewählten Filter.**
Die übrigen Tests des großen Composition-Harness wurden durch die ausdrücklich
gewählten Filter nicht ausgewählt; die Zahl ist keine workspaceweite Abnahme.
Der strenge Bibliotheks-Lint `cargo clippy --locked -p
brassclaw_reborn_composition --features skills-db --lib -- -D warnings` besteht.
Alle ausgewählten Testprogramme und der echte Monty-Worker sind mit dem normalen
optimierten Testprofil kompiliert. Die tatsächlichen `__eh_frame`-Größen liegen
bei 1.239.676 Bytes (Worker) und 14.008.784 Bytes (endgültiger Composition-Harness),
beide unter der vorgeschriebenen 16-MiB-Grenze.

Der erste vollständige Paketlauf erreichte die Kernquellen und beide
Source-Jobs mit jeweils 328 Referenzen, scheiterte später jedoch am fehlenden
`BRASSCLAW_TEST_MODEL_ARTIFACT_ROOT`. Dieser Gesamtlauf ist nicht als bestanden
gezählt. Der ursprüngliche Fehllog bleibt erhalten. Der unveränderte Harness
wurde anschließend ausschließlich für diesen einen Fall erneut ausgeführt und
besteht vollständig mit folgenden tatsächlich geprüften Voraussetzungen:

- Die sechs Originaldateien wurden durch den vorhandenen Owner
  `crates/brassclaw_model_encoding/tests/prepare_ornith_originals.py` anhand von
  `ornith-originals.json` beschafft und einzeln auf Größe und SHA-256 geprüft.
  Modellrevision: `3a8b7f60f01d9df1d2191c62c4e7fc0dd311e779`.
- Die nur für den Test angelegte, anschließend vollständig isolierte Python-
  Umgebung verwendet die vorhandenen Pins Transformers 5.22.1, Jinja2 3.1.6 und
  Torch 2.15.0. `pip check`, die aufgezeichnete Paketliste und der tatsächliche
  Offline-Oracle-Vorlauf sind erfolgreich. Globale Python-Pakete wurden nicht
  ersetzt; die erste Installationswarnung zur übernommenen Systemumgebung ist
  im Original-Log sichtbar und durch die Isolation behoben.
- `BRASSCLAW_TEST_MODEL_ARTIFACT_ROOT`, `BRASSCLAW_TEST_PYTHON`, der Test-PATH und
  `HF_HUB_OFFLINE=1` wurden dem einzelnen letzten Test explizit übergeben.
  Es wurden keine Modellgewichte geladen und keine produktive Modellwahl,
  Servingkonfiguration oder externe Nachrichten-/Kalenderdaten verändert.

Die bereits bestandenen GSuite-/Engine-Fälle wurden mit exakt unveränderten
Quell-/Artefaktidentitäten wiederverwendet. Die geänderte Composition wurde neu
kompiliert und erneut geprüft. Keine Testbehauptung wurde abgeschwächt. Nach dem
letzten Lauf bestätigte die Prozessprüfung das Ende aller zugehörigen privaten
PostgreSQL-, Worker-, Build- und Bereinigungsprozesse.

## Veröffentlichung und Grenzen

Der Veröffentlichungsumfang umfasst 384 Markdown-Dateien und die zwei gezielt
korrigierten Rust-Dateien. `speedup2.md` bleibt lokal; bestehende fremde Änderungen
gehören nicht zum Commit. Die nach Testende vervollständigten Berichte sind keine
eingebetteten Compiler-/Seed-Eingaben. Ihre Änderungen erfordern unter der
Entwicklungspolicy keinen weiteren identischen Build. Die ursprünglichen
Compilerquellen und endgültigen Programmhashes bleiben im Nachweis erhalten.

Diese Abnahme belegt die aufgeführten nativen Pfade und Integritätsverträge.
Sie ist keine allgemeine v3-Fertigstellung, neue Komponentenfreigabe für andere
Scopes, Produktionsinstallation, externe Providerqualifikation oder plattform-
übergreifende Abnahme. Git-Commit, Push und gegebenenfalls spätere GitHub-CI
haben getrennte Ergebnisstände.
