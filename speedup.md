> **Current scope / source correction — 2026-11-26 (F190):** SP05 scope clarification: development/release qualification and authored-change tests remain allowed; ordinary installation/start/restart/upgrade transfers exact canonical shipped validation without rerunning component Q1/behavior/human-Q2. Test-support infrastructure alone does not prove a startup conflict. scripts/validation_run and proposed artifact paths remain planned until real files exist. Resolve machine/provider prerequisites from the operator local test environment, not historical IP examples. Current support: [implementation-status.md](docs/implementation-status.md).

# Speedup — schnellere Entwicklung, gezielte Tests und begrenzte Artefaktaufbewahrung

Datum: 2026-11-12. Status: **Umsetzungsplan; noch nicht implementiert.**

## 1. Ziel und Grenzen

Die fünf Verbesserungen werden gemeinsam umgesetzt:

1. Zusammenhängende Korrekturen vor einer Compilation bündeln.
2. Kleine Prüfungen früh ausführen und teuren PostgreSQL-/Monty-Startup nur an
   den tatsächlich betroffenen Integrationsgrenzen wiederholen.
3. Temporäre Executable-Kopien nach abgeschlossenem Gebrauch freigeben und
   benötigte Entwicklungsreferenzen einmal pro Inhalt aufbewahren.
4. Den warmen Compiler-Cache bevorzugt erhalten.
5. Ergebnisse einmal aufzeichnen und von Statusdokumenten aus referenzieren.

Ergänzend wird die vorhandene Linux-Testmaschine `brassclaw2`
(`192.168.10.170`) für Tests einer installierten Anwendung genutzt. Ein exakt
gebautes Linux-Anwendung-/Worker-Paar dient mehreren geeigneten Produktfällen.
Das entlastet den Entwicklungsrechner und reduziert wiederholten Stack-Aufbau,
ohne notwendige interne Testbuilds oder plattformspezifische Prüfungen zu ersetzen.

Dieser Plan ändert Entwicklungswerkzeuge und Testorganisation. Produkt-Approval,
exakte Originale, Q1/Behavior/Q2, echte Seed-Qualifikation, Kernel-Prüfungen,
Effektzustände, Task-Pins und notwendige Wiederaufnahme-Artefakte bleiben erhalten.
Ein Entwicklungsnachweis ersetzt keinen dieser Produktverträge. Fehler werden
nicht durch längere Timeouts, größere Pools, Test-Skips oder schwächere Orakel
in erfolgreiche Ergebnisse verwandelt.

Es gibt keinen neuen Produktdiensttyp, keine parallele VM innerhalb einer Instanz, keinen neuen
Approval-Store und keine SQL-Migration für diese Optimierung. Bestehende Bob-
Pakete behalten ihre Zuständigkeiten. Die Umsetzung folgt der
[Entwicklungspolicy](docs/development-policy.md) und dem
[Paketboard](docs/development-package-board.md). Vor Änderungen in komplexen
Subsystemen sind deren aktuelle Guides zu lesen. Dieser Plan beauftragt keine
Bereinigung laufender oder fremder Arbeiten.
Die isolierte Testinstallation betreibt ihren eigenen normalen Instanzdienst
mit genau einer globalen Monty-VM. Ihre Deployment-/Testkoordination bleibt bei
dem bestehenden Orchestrator-Chat **„Repository-Architektur erfassen“**.

## 2. Beobachtete Ausgangslage

Lesende Messung am 12. November; Werte sind Momentaufnahmen, keine Reservierungen:

| Ort oder Lauf | Beobachtung |
| --- | --- |
| `/Users/ollama/brassclaw-target/debug` | etwa 41 GiB, davon 25 GiB incremental und 15 GiB deps |
| `target/validation/bob-native-repair-20261105` | etwa 45 GiB |
| dessen `run-43-composition` | etwa 20 GiB, überwiegend `owned-tmp`; `binaries` etwa 372 MiB |
| `docs/validation` | etwa 2,5 MiB |
| Run 43 | 588 Sekunden Compilation; ausgewählter nativer Batch 3.725 Sekunden, zwölf ausgeführte Tests |

Die Validation-Verzeichnisse liegen auf der externen SSD, der kanonische Cargo-
Cache auf der internen SSD. Freigabe auf einem Volume schafft keinen Platz auf
dem anderen. Summierte Dateigrößen sind bei Clones/Hardlinks nicht automatisch
physisch rückgewinnbarer Platz; vor/nach einer Bereinigung das jeweilige Volume
messen.

Konkrete Ausgangspunkte:

- Die historischen Run-43-Runner unter `target/validation/.../original-runner.py`
  und `selected-native-1/original-runner.py` kompilieren und führen Tests mit
  eigenen Skripten aus. Sie kopieren Binaries und legen pro Test `TMPDIR` unter
  `owned-tmp` an, besitzen aber keine abschließende Bereinigung dieser Verzeichnisse.
- `crates/brassclaw_host_runtime/src/native_image.rs` erzeugt private Kopien mit
  `brassclaw-native-` und `brassclaw-packaged-`. Beide Typen besitzen bereits
  `TempDir`-Lebensdauern. Eine fehlende Freigabe des letzten Owners oder ein
  Prozessabbruch ist zu untersuchen; ein Leak ist durch die Größe allein nicht bewiesen.
- `runtime/test_pg.rs` verbietet Pool-Wiederverwendung über unabhängige Tokio-
  Runtimes. `tests/common/native_pg.rs` besitzt Server, Pool und Datenverzeichnis
  und stoppt den Server vor dem Entfernen seiner Dateien.
- `scripts/local_build.py` serialisiert Cargo und prüft die bestehenden
  Speicherplatzgrenzen; Whole-target-Clean ist bereits gesperrt.
- `LOCAL_TEST_ENV.md` weist `brassclaw2` als Anwendungstestmaschine aus; dokumentiert
  sind DietPi/Linux x86_64 und der getrennte Modellhost `brassclaw`. Die Angaben
  ersetzen keine aktuelle Readiness-/Kapazitätsprüfung. Cargo war dort bei der
  früheren Erhebung nicht vorhanden und wird für Binary-Produktprüfungen nicht benötigt.
- `install.sh` lädt bisher ein geprüftes Release-Paar und verwendet unter Linux
  unter anderem den festen Dienst `brassclaw`, `/etc/brassclaw/secrets.env` und
  Port 3000. `uninstall.sh` inventarisiert breit. Ein bloßes Umbenennen dieser
  Skripte isoliert keine Testinstanz. Die aktuelle Entwicklungspolicy verlangt
  lokale Tests; die neue Remote-Produktstrecke braucht eine ausdrückliche Ausnahme.
- Die Entwicklungspolicy verlangt bereits gebündelte Korrekturen, gezielte
  Validierung und Wiederverwendung gültiger Ergebnisse. Sie erlaubt die
  Entsorgung fehlgeschlagener/überholter Zwischenlauf-Binaries nach dem Receipt.
- `AGENTS.md`, `CLAUDE.md`, Komponenten-Guides und `CHANGELOG.md` werden teilweise
  durch `builtin_bootstrap.rs`, `prefix_reference_seeds.rs`,
  `prefix_installation_baseline.rs` und `prefix_release_documents.rs` eingebettet.
  Ihre Änderung kann reale neue Binär-/Seed-Bytes erzeugen. Nicht jede Markdown-
  Änderung ist daher eine reine Dokumentationsänderung.

Historische Runner und Receipts bleiben unverändert. Sie dienen als Eingang für
die Migration, nicht als künftig parallel gepflegte Implementierungen.

## 3. Dateien und Zuständigkeiten

Die neuen Dateinamen sind geplante Entwicklungswerkzeuge, keine vorhandenen APIs.
Zusätzliche bei der Caller-Inventur gefundene aktive Runner werden vor Änderung
mit Pfad im bestehenden Paketboard ergänzt; kein impliziter Blanket-Umbau.

| Dateien | Geplante Änderung |
| --- | --- |
| `docs/development-policy.md` | Build-Bündelung konkretisieren; Nachweisformat vereinheitlichen; Aufbewahrung, Ablauf und Bereinigungsreihenfolge festlegen |
| `docs/build-environments.md` | Kanonischen Runner, Artefaktablage, getrennte Volumes und cache-schonende Bereinigung dokumentieren |
| `docs/development-package-board.md` | Pakete/Abhängigkeiten zuweisen; Status nur mit Verweisen auf kanonische Ergebnisse |
| `docs/implementation-status.md`, `docs/validation/2026-11-03-bob-repair-progress.md` | Aktuelle Zusammenfassungen auf denselben Nachweis verweisen lassen; ältere Beobachtungen erhalten |
| `Repair_bob_1_v3_at_k3.md`, `Repair_bob_2_v3_at_k3.md`, `Repair_bob_3_v3_at_k3.md` | Validierungsabschnitte auf gemeinsame Arbeitsweise verweisen lassen; Bob-Exitkriterien erhalten |
| `AGENTS.md`, `CLAUDE.md` | Nur tatsächlich widersprüchliche Build-/Retention-Anweisungen angleichen, sonst unverändert lassen; Einbettungsfolgen berücksichtigen |
| `scripts/validation_run.py` — neu | Einen versionierten lokalen Compile-/Test-Runner aus den aktiven Runnern konsolidieren |
| `scripts/validation_artifacts.py` — neu | Entwicklungsartefakte nach Inhalt ablegen, aktive Nutzung und Aufbewahrung verwalten, gezielt bereinigen |
| `scripts/test_validation_run.py`, `scripts/test_validation_artifacts.py` — neu | Fehler-, Wiederverwendungs-, Abbruch- und Löschschutzfälle ohne große Cargo-Builds prüfen |
| `scripts/local_build.py`, `scripts/test_build_environments.py` | Disk-Diagnose und Bereinigungsintegration; bestehende Cargo-Locks und Target-Regeln beibehalten |
| `scripts/ci/classify-test-scope.sh`, `scripts/ci/test-classify-test-scope.sh` | Neue Entwicklungswerkzeuge und eingebettete Dokumente zutreffend klassifizieren |
| `.github/workflows/reborn-tests.yml` | Kleine Python-/Classifier-Regressionen im bestehenden `installer`-Job ausführen; dessen Bezeichnung um Entwicklungswerkzeuge erweitern, bestehende Installer-Prüfungen erhalten |
| `install-testsystem.sh`, `uninstall-testsystem.sh` — neu | Dünne Einstiegspunkte für ein explizites Testpaket und ausschließlich die zugehörige isolierte Testinstanz |
| `install.sh`, `scripts/install_common.sh` — letzteres neu | Gemeinsame überprüfte Installations-, Staging-, Pair-/Rollback- und Readiness-Logik herauslösen; Release-Einstieg und bisherige Defaults erhalten |
| `uninstall.sh`, `scripts/uninstall_common.py` — letzteres neu | Gemeinsame Pfad-/Prozess-/Ownership-Prüfungen wiederverwenden; Test-Einstieg auf explizites Installationsmanifest beschränken; bestehenden Standalone-Uninstaller erhalten |
| `scripts/testsystem.py`, `scripts/test_testsystem.py` — neu | Explizite Paketübergabe, Remote-Deployment-/Lauf-Lock, Testauswahl und Einsammeln über den vorhandenen Validation-Runner; kleine Regressionen |
| `scripts/test_installer.py`, `scripts/test_uninstaller.py` | Release-/Standalone-Kompatibilität und isolierte Testinstallation/-entfernung prüfen |
| `docs/testsystem.md` — neu; `LOCAL_TEST_ENV.md` — vorhandene lokale, Git-ignorierte Datei | Reproduzierbaren Ablauf dokumentieren; verifizierte Hostdaten nur lokal aktualisieren, keine Zugangsdaten ins Repository übernehmen |
| `crates/brassclaw_reborn_composition/src/runtime/test_pg.rs`, `tests/common/native_pg.rs` desselben Crates | Phasenmessung und klar begrenzte Fixture-Lebensdauer; gemeinsame unveränderliche Eingänge ermöglichen |
| `crates/brassclaw_reborn_composition/src/runtime/tests/qualified_source_review_tests.rs`, `qualified_source_progress.rs`, `private_work_admission_tests.rs`, `private_intent_custody_tests.rs`, `private_delivery_snapshot_tests.rs`, `qualified_source_snapshot_lock_tests.rs` | Kleine Vertragsprüfungen von echten Lifecycle-Fällen trennen; Diagnose-/Shutdown-Helfer wiederverwenden |
| `crates/brassclaw_reborn_composition/src/runtime/test_validation_support.rs` — neu, falls kein geeigneter vorhandener Helfer | Nur gemeinsames Test-Setup, Messung und Shutdown; Einbindung in `src/runtime.rs` unter den tatsächlichen Test-/Feature-Gates |
| `crates/brassclaw_host_runtime/src/native_image.rs` und vorhandene Native-Image-Tests | Owner-Freigabe prüfen; nur bei bewiesenem Defekt korrigieren, keine globale Runtime-Deduplizierung als Voraussetzung |
| `crates/brassclaw_reborn_composition/src/installed_monty_catalogue.rs`, `global_task_factory.rs`, `global_monty_driver.rs`, `runtime.rs` | Nur source-bestätigte Owner-/Shutdown-Ursachen der temporären Kopien beheben; mit den bestehenden Bob-Ownern verbinden |

`Cargo.toml`, `Cargo.lock`, `.cargo/config.toml`, Build-Profile, Modal-Controller
und CI-Workflows erhalten keine pauschale Änderung. Ein weiterer lokaler Cargo-Target-Cache,
reduzierte Debug-/Overflow-/Unwind-Prüfungen oder ein neues Build-System gehören
nicht zum Plan. `scripts/ci/run-reborn-root-partition.sh` bleibt für seine Root-
Integrationsmatrix zuständig; der lokale Bob-Runner ersetzt diese Coverage nicht.

## 4. Umsetzung in abhängigen Arbeitspaketen

### SP-01 — Bestand, Build-Bündel und ein verbindlicher Prüfauftrag

- [ ] Aktuellen HEAD, laufende Compiler/Testprozesse, Locks und Source-Freeze
  abgleichen. Aktive private N/Q/R/S-Nachfolger nicht als integrierte Grundlage
  behandeln. Keine laufende Arbeit abbrechen oder ihre Eingänge ändern.
- [ ] Aktive Compile-/Test-/Cleanup-Runner inventarisieren, einschließlich der
  tatsächlich verwendeten Skripte außerhalb des Repos. Historische Kopien nur lesen.
- [ ] Im Paketboard pro zusammenhängendem Paket erwartetes Verhalten, betroffene
  Producer/Consumer, relevante Dateien/Features, vorhandene gültige Ergebnisse,
  offene Diagnosen und die kleinste nötige Prüfung zusammen festhalten.
- [ ] Vor Compilation sämtliche source-sichtbaren Fehler des Pakets beheben und
  den verbundenen Diff prüfen. Zwischencompilation nur für eine konkret benannte
  blockierende Frage. Unabhängige Arbeiten nicht zu einem riesigen Paket verkleben.
- [ ] Prüfungsauswahl im Runner als explizite Liste mit Voraussetzung und Claim
  abbilden. Nicht benötigte `check`/`build`/`test --no-run`/Clippy-Doppelketten
  vermeiden; ein Testbuild liefert bereits seinen Compilation-Nachweis.
- [ ] Worker nur neu bauen, wenn seine tatsächlichen Eingänge geändert sind.
  Cargo-Artefaktmeldungen, Depfiles, Build-Skripte, eingebettete Dateien,
  Features, Toolchain, Profile und relevante Umgebungswerte berücksichtigen.
  UUID-, HEAD- oder Crate-Präfix-Gleichheit allein ist kein ausreichender Beweis.
  Bei unvollständigem Eingangsbild konservativ neu bauen.

**Abnahme:** Ein repräsentatives Paket hat vor dem Build genau einen knappen
Prüfauftrag; kein Build wird nur für einen weiteren Statusbericht wiederholt.

### SP-02 — Einen versionierten Runner und ein Ergebnis pro Ausführung schaffen

- [ ] `scripts/validation_run.py` aus den tatsächlich verwendeten Funktionen
  konsolidieren: Plan/Listing, einmalige Compilation, Artefaktermittlung,
  Ausführung exakter Selektoren und abschließende Disposition. Kein neuer Broker.
- [ ] Bestehenden `scripts/local_build.py`-Lock genau einmal verwenden; keine
  verschachtelten Cargo-Locks. Tests dürfen aus unveränderten erhaltenen Binaries
  ohne Cargo laufen. Screen und bestehende Laufzeit-/DB-Locks weiter verwenden.
- [ ] Worker-/Modell-/Oracle-Eingänge, Features, Environment und Profile explizit
  übernehmen; keine kopierten Secrets und keine stillen Ersatzmodelle/-pfade.
- [ ] Vor Ausführung Testnamen gegen echtes Listing und Ignored-Liste prüfen.
  Nulltreffer, ignorierte Fälle, Fehler und durch Voraussetzungen gesperrte Fälle
  getrennt ausweisen; sie sind keine bestandenen Tests.
- [ ] Bestehende `source.json`, `applied.json`, Logs, `completed.json`,
  `artifacts.json` und gesonderte Acceptance-Schritte wiederverwenden. Vollständige
  Quellen nur hashen; keine vollständigen Source-Kopien pro Lauf anlegen.
- [ ] Vollständigen historischen Snapshot weiter erfassen, aber Ergebnisgültigkeit
  pro tatsächlichem Eingangs-/Claim-Umfang bewerten. Ein neuer HEAD allein macht
  ein unverändertes Binary nicht ungültig. Änderungen eingebetteter Quellen
  dagegen erkennen; unbekannte Abhängigkeiten verhindern die Wiederverwendung.
- [ ] Das Ergebnis enthält einmal: Ausführung/Reuse, ursprünglicher Nachweis,
  exakter Selector, Binary-Hash, Eingänge, Dauer, Ergebnis, Einschränkung und
  Cleanup-Zustand. Wiederverwendete Ergebnisse nie als neue Ausführung zählen.
- [ ] Neue Läufe ausschließlich über diesen Runner starten. Historische
  `original-runner.py` unverändert erhalten; außerhalb liegende aktive Runner
  auf Aufruf/Parameter des kanonischen Runners umstellen und danach stilllegen.

**Tests:** Argumente ohne Shell, Listing/Ignore/Nulltreffer, Teilfehler, Gate,
Abbruch, falsches Binary, veränderte eingebettete Datei, irrelevante Dokueditierung,
fehlende Reuse-Eingänge und atomare Ergebnisdateien. Reale Prozessausführung mit
kleinem Hilfsprozess prüfen; Erfolg nicht nur aus einem injizierten Flag ableiten.

### SP-03 — Entwicklungsartefakte einmal pro Inhalt ablegen und sicher freigeben

- [ ] In `scripts/validation_artifacts.py` einen lokalen, nach SHA-256 adressierten
  Objektbereich unter der bestehenden Validation-Ablage implementieren. Receipts
  referenzieren Hash/Größe/Objekt; verschiedene Läufe kopieren identische Binaries
  nicht erneut. Der Bereich ist kein produktiver Tool-/Checkpoint-Store.
- [ ] Objekte über private Staging-Datei, vollständigen Hash und atomare
  Veröffentlichung anlegen. Gleichzeitige gleiche Veröffentlichung und
  Hash-Konflikte behandeln; vorhandene Bytes vor Wiederverwendung verifizieren.
  Keine Hardlinks auf mutable Cargo-Ausgaben oder produktive/private Runtime-Kopien.
- [ ] Aufbewahrung unterscheiden: aktive Nutzung; akzeptiertes Referenzartefakt;
  ausdrücklich benannte offene Diagnose; fehlgeschlagener/überholter Zwischenlauf.
  Letzterer braucht nach Ergebnisaufzeichnung gewöhnlich nur seine kleinen Nachweise.
  Diagnose-Pins nennen Grund und zuständigen Owner und werden bei Abschluss entfernt.
- [ ] Runner reserviert pro Test ein eindeutig besessenes temporäres Verzeichnis
  und hält seine Nutzung bis Prozess-/Kindprozessende fest. Nach Erfolg, Fehler,
  Timeout oder Abbruch zuerst tatsächliches Ende von Worker, PostgreSQL und
  zugehöriger IO feststellen; danach im `finally` temporäre Kopien entfernen.
  Ein bloßes PID-Fehlen oder eine alte PID mit anderer Identität genügt nicht.
- [ ] Bei unbestätigtem Ende Dateien behalten und Cleanup als offen melden.
  Kein Erfolg des Gesamtpakets bei unbemerktem Cleanup-Fehler; tatsächliches
  Testergebnis und Cleanup-Fehler getrennt erhalten.
- [ ] Einen Dry-run und expliziten Apply-Pfad für Altbestände anbieten: nur eigene
  freigegebene Wurzeln, keine Symlink-/Pfad-Ausbrüche, keine fremden TMP-Verzeichnisse,
  keine aktiven Prozesse, unbekannten Referenzen oder produktiven DB-Daten löschen.
  Apply prüft Identität und Referenzen unmittelbar vor Löschung erneut.
- [ ] Garbage Collection mit Publish/Pin/Ausführung serialisieren. Ein Objekt darf
  erst ohne aktive Nutzung, Acceptance-Referenz und Diagnose-Pin verschwinden.
  Keine reine Alters- oder Dateinamenheuristik als Löschberechtigung.
- [ ] Bestehende akzeptierte Artefakte zunächst lesekompatibel referenzieren.
  Migration kopiert/verifiziert einmal, aktualisiert nur einen neuen Locator und
  entfernt eine alte Kopie erst nach bewiesener Erreichbarkeit. Historische
  Receipts und darin behauptete Ergebnisse bleiben unverändert; Restore funktioniert
  mit altem Pfad oder dem ausdrücklich dokumentierten Locator.

**Tests:** Gleicher Inhalt nur einmal; anderer Inhalt getrennt; parallele Publikation;
unterbrochenes Staging; Korruption; laufender Test und Kindprozess; stale Owner;
Cleanup nach Erfolg/Fehler/Signal; Diagnose-/Acceptance-Pin; Symlink-Ausbruch;
gleichzeitiges GC/Publish; historischer Locator. Tatsächlich freigegebene Blöcke messen.

### SP-04 — Ursache der vielen privaten Executable-Kopien beheben

- [ ] In `native_image.rs`, Catalogue, Factory, Driver und Shutdown die tatsächlichen
  letzten Owner verfolgen. Anzahl, Bytes und Ende der Capture-/Owner-Lebensdauer
  im Test erfassen, ohne Secret-/Payload-Logging. Keine globale Retention-Telemetrie
  oder neue Produktkonfiguration dafür einführen.
- [ ] Nachweisen, ob Kopien innerhalb eines laufenden Tests wegen gültiger Pins
  bestehen, wegen nicht beendeter Tasks/Arc-Zyklen bleiben oder erst durch harten
  Prozessabbruch zurückbleiben. Diese Ursachen getrennt korrigieren.
- [ ] Bei bestätigten Owner-Defekten vorhandene Shutdown-/Join-/Drop-Pfade reparieren;
  bestehende Bob-Owner liefern die Korrektur. Nicht die notwendige Lebensdauer
  alter Task-/Artifact-Selektionen verkürzen und keinen schwachen globalen Cache einführen.
- [ ] Mutations-/Korruptionstests behalten private Kopien. Native laufende Identität,
  Mac-cdhash, Linux-/Windows-Verifikation und vollständige Integritätsprüfung erhalten.
  Entwicklungs-CAS ersetzt `NativeExecutableImage`/`PackagedExecutableImage` nicht.
- [ ] Falls die Runtime korrekt freigibt, diesen Befund festhalten und nur SP-03s
  Prozessende-Bereinigung einsetzen; keine unbegründete Produktänderung erstellen.

**Abnahme:** Normaler letzter Owner entfernt seine private Kopie; längere echte
Pins halten sie weiter; Abbruchreste werden nach bestätigtem Prozessende freigegeben.

### SP-05 — Prüfungen staffeln und unveränderliche Voraussetzungen wiederverwenden

- [ ] In den genannten Source-/Private-Work-Testdateien pro Fall markieren:
  reine Form-/Vertragslogik, tatsächliche PG-Transaktion, Factory/Global-Monty-
  Integration oder vollständiger Startup-/Recovery-/Upgrade-Fall.
- [ ] Reine Decoder-, Schema-, Input-, Auswahl- und Fehlerklassifikationsfälle in
  ihre bestehenden Owner-Module verlagern beziehungsweise dort ergänzen; sie
  brauchen keinen vollständigen Produktstart. Mindestens der betroffene echte
  Verbraucher bleibt als Integrationstest erhalten. Kein Test-Bypass im Produkt.
- [ ] Zeit im vorhandenen Testsupport getrennt für PG-Start/Migration, Capture,
  Qualifikation, Runtime-Startup, eigentliche Operation und Shutdown erfassen.
  Erst daraus entscheiden, welches Setup tatsächlich teuer und wiederverwendbar ist.
- [ ] Prozessunabhängige, unveränderliche Eingänge wie Worker-/Modell-/Oracle-
  Dateien über verifizierte Referenzen wiederverwenden. Qualifikationsnachweise
  nur über bereits unterstützte originale Reader und exakte Gültigkeitsregeln
  konsumieren. Fehlt dieser Produktpfad, bleibt die echte Qualifikation erhalten.
- [ ] Kein PgPool, kein lebender Tokio-/Monty-Zustand, keine Claims, Settings-
  Revisionen oder Fehlereffekte zwischen unabhängigen Tests teilen. Kein
  prozessweiter Warm-Runtime-Singleton. `test_pg.rs`-Vertrag beibehalten.
- [ ] Nur innerhalb eines bewusst zusammengehörigen Szenarios mit derselben
  Runtime mehrere Assertions zusammen ausführen, wenn keine davon frischen Start,
  vorherigen Schema-Stand, Poolgröße eins, Cancellation, Upgrade oder Recovery prüft.
  Eigene UUIDs allein beweisen keine Isolation; Hintergrundworker mit einbeziehen.
- [ ] Geeignete gemeinsame Helfer in vorhandenem Testsupport beziehungsweise
  `test_validation_support.rs` kapseln. Keine riesigen Szenarien, die den ersten
  Fehler hinter vielen Folgefehlern verbergen. Pro Teilprüfung eigenes Ergebnis.
- [ ] Bei Fixture-Wiederverwendung Settings, DB-Zustand, laufende Tasks und
  Shutdown nachweisen. Wo dieser Nachweis teurer/unsicherer wäre, private Fixture
  behalten. Schema-Template-/DB-Cloning ist keine Voraussetzung dieses Plans.
- [ ] Frische vollständige Startup-, ACK-Loss-, Cold-Readback-, Shutdown-, Pool-one-,
  Upgrade- und Produktpfadfälle weiterhin an den betroffenen Gates ausführen.
  Test-Parallelität erst nach Prüfung realer Prozess-/Speichergrenzen ändern;
  Thread-Semaphoren gelten nicht automatisch über getrennte Testprozesse hinweg.

**Abnahme:** Kleine Prüfungen starten keinen unnötigen Gesamtstack. Die betroffenen
Integrationsverträge bleiben durch echte PG-/Monty-/Host-Ausführungen abgedeckt.
Vorherige Testnamen und absichtlich ersetzte Fälle werden lückenlos zugeordnet.

### SP-06 — Speicherplatz zuerst außerhalb des warmen Cargo-Caches zurückgewinnen

- [ ] `local_build.py`-Diagnose um getrennte Anzeige für Cargo-Volume und
  Artefakt-Volume ergänzen. Die Grenzen von 15 GiB frei und höchstens 90 Prozent
  Belegung sowie der kanonische Target und Build-Lock bleiben bestehen.
- [ ] Bereinigungsreihenfolge in Policy und Build-Dokument festlegen: beendete
  eigene Test-TMP-Kopien; freigegebene redundante/überholte Entwicklungs-Binaries;
  unreferenzierte Objekte; erst dann gezielte diagnostizierte Cargo-Reste.
- [ ] Automatische Löschung auf nachgewiesen eigene disposable Artefakte begrenzen.
  Bei weiterhin zu wenig Platz stoppen und konkrete Optionen zeigen; kein
  automatisches `cargo clean -p`, Whole-target-Clean oder Löschen von DB-/Produktdaten.
- [ ] Aktive und für die nächsten notwendigen Builds relevante Incremental-
  Sessions, Depfiles, Libraries und Fingerprints bewahren. Paket-Clean bleibt
  letzte begründete Option unter Cargo-Lock, nach Sicherung benötigter Referenzen.
- [ ] Altbestände per Dry-run einzeln klassifizieren und erst nach Prüfung bereinigen.
  Run 43 ist ein Kandidat zur Untersuchung, keine pauschal freigegebene 20-GiB-Löschung.
  Jeder Bereinigungsvorgang erhält eine knappe Liste von Identität, Grund und Bytes.

**Abnahme:** Ein kapazitätsbedingter Lauf gewinnt nachgewiesen Platz, ohne den
warmen relevanten Compiler-Cache oder benötigte Nachweise zu verlieren.

### SP-07 — Dokumentation und CI einmal konsistent anschließen

- [ ] Die Policy als normative Arbeitsregel führen. Build-Dokument erklärt
  Bedienung; Paketboard zeigt Zuständigkeiten und kurze aktuelle Zustände;
  Implementierungsindex und Bob-Fortschritt verlinken dieselben Receipts.
- [ ] Keine vollständigen Testlisten, Logs und Ergebniszahlen in mehrere
  Fortschrittsdokumente kopieren. Historische Einträge nicht umschreiben;
  einen knappen aktuellen Verweis ergänzen. Genau ein Acceptance-Ergebnis je Claim.
- [ ] Neue Entwicklungswerkzeuge im CI-Scope-Classifier erfassen; ihre Python-
  Regressionen als kleine lokale/CI-Prüfung in `.github/workflows/reborn-tests.yml`
  im vorhandenen `installer`-Job ergänzen: beide neuen Python-Tests sowie
  `scripts/ci/test-classify-test-scope.sh`. Job-/Step-Bezeichnungen passend
  erweitern, Installer-Prüfungen erhalten. Keine zweite CI-Pipeline und kein
  zusätzlicher Compiler-/Modal-Job für diese Skripte. Plattformabhängige
  Prozessprüfungen explizit behandeln statt auf einer Plattform Erfolg zu fingieren.
- [ ] Eingebettete Markdown-Dateien ausdrücklich von reinen Dokumenten trennen.
  Classifier-Tests für `CHANGELOG.md`, `AGENTS.md`, `CLAUDE.md` und die vier
  Komponenten-Guides ergänzen. Bestehende Output-Verträge des Classifiers erhalten;
  bei Änderung alle aufrufenden Workflows gemeinsam aktualisieren.
  Der aktuelle Aufrufer ist der `changes`-Job in `.github/workflows/reborn-tests.yml`;
  auch dessen separate Runtime-/Replay-Risikofilter auf Widersprüche prüfen.
- [ ] Nur bei tatsächlich widersprüchlichen Root-Anweisungen `AGENTS.md`/`CLAUDE.md`
  ändern; ansonsten auf die bereits delegierte Policy setzen. Vor endgültigem
  Compile alle nötigen eingebetteten Dokumentänderungen zusammen abschließen.
- [ ] In den Bob-Plänen ausschließlich Arbeits-/Nachweisverweise angleichen.
  Kein offener Bob-Schritt wird durch schnellere Tests automatisch abgeschlossen.

### SP-08 — Installierte Linux-Produktstrecke auf brassclaw2 anschließen

#### Zuständigkeit und Testauswahl

- [ ] Der Chat „Repository-Architektur erfassen“ wählt den exakten überprüften
  Integrationsstand und die Testserie aus und hält die alleinige Deployment- und
  Abnahmezuständigkeit. Build-Chats liefern Artefakte; sie installieren oder
  überschreiben die gemeinsame Testinstanz nicht unabhängig voneinander.
- [ ] `docs/development-policy.md` und `docs/build-environments.md` gemeinsam
  aktualisieren: Linux-Produktprüfungen auf `brassclaw2` unter Supervisor-Verantwortung
  erlauben. Kleine Unit-/Vertragsprüfungen, interne Transaktions-/Fehlerinjektion
  und macOS-Native-/Signaturfälle bleiben an ihren bisherigen geeigneten Orten.
  Die Ausnahme erlaubt keinen allgemeinen Remote-Cargo-Testbetrieb, keine
  zusätzlichen bezahlten Builds und keine Änderung des Modellservers.
- [ ] Im Prüfauftrag jedem geeigneten Fall zuordnen: bestehender interner Test,
  installierte Linux-Instanz oder weiterhin erforderliches Plattformgate.
  Installation, Readiness, unterstützte API-/WebUI-Abläufe, echte PG-/Monty-
  Ausführung, Service-Stop/Restart, Upgrade und Deinstallation als Kandidaten
  aufnehmen. Wiederaufnahme nur im tatsächlich unterstützten Umfang prüfen;
  offene Recovery-Verträge nicht als bereits implementiert voraussetzen.
- [ ] Doppelte Vollstack-Tests erst ablösen, wenn derselbe Claim auf dem
  installierten Pfad nachweislich abgedeckt ist. ACK-Loss-/Lock-/interne Rust-
  Fälle ohne entsprechenden Zugriff bleiben erhalten. Browsertests weiterhin
  durch den bestehenden Browser-Testpfad ausführen, bei Bedarf per SSH-Tunnel.

#### Hostaufnahme und exakte Artefaktübergabe

- [ ] Vor Remote-Arbeit `LOCAL_TEST_ENV.md` lesen, Alias `brassclaw2` verwenden
  und Hostidentität per SSH mit Host-Key-Prüfung verifizieren. Aktuelle Architektur,
  Distribution/glibc, CPU/RAM, freie Volumes, vorhandene Dienste/Listener, geeignete
  Pfade und bestehende Installationen lesend aufnehmen. Kein Hardwarevorteil
  oder freie Maschine allein aus der IP-Adresse ableiten.
- [ ] Linux-Anwendung und `monty_worker` über den bereits zugelassenen passenden
  Linux-Buildpfad erzeugen beziehungsweise exakt gültige Artefakte wiederverwenden.
  Kein macOS-Binary übertragen, kein altes Release als Nachweis neuer Änderungen
  verwenden. Eine Apple-Builder-Qualifikation qualifiziert keinen Linux-Builder;
  fehlenden Buildpfad sichtbar behandeln, bevor Kosten oder neue Compiler entstehen.
- [ ] Ein unveränderliches Testpaket mit Anwendung, Worker, tatsächlicher Build-
  Zusammenstellung, Commit plus gegebenenfalls Diff, Zieltriple, Features/Profil,
  Toolchain, Prüfsummen und benötigten Paketdateien erstellen. Beide Binaries
  gehören zur gleichen belegten Zusammenstellung. Manifest und Bytes auf Sender
  und Empfänger prüfen; keine Keys, Instanztokens oder Modellcredentials einpacken.
- [ ] `scripts/testsystem.py` als schmalen Adapter des SP-02-Runners umsetzen:
  Upload in eigenes Staging, Prüfung, explizite Installation, Readiness, Status,
  Testaufruf und Collection. Remote-Prozess-Exit und SSH-Verbindungsverlust
  unterscheiden; bei unbekanntem Ausgang zuerst Status/Originale lesen und
  nicht Installation, Effekte oder ganze Tests blind wiederholen.
- [ ] Einen hostseitigen exklusiven Deployment-/Test-Lock mit tatsächlicher
  Laufidentität verwenden. Lock über die Testserie halten; Netzverlust darf keinen
  konkurrierenden Deploy zulassen. Native und Modal Build-Locks bleiben separat.

#### Installer wiederverwenden und die Testinstanz isolieren

- [ ] `install-testsystem.sh` nimmt ein ausdrücklich gewähltes lokales Testpaket
  entgegen. Gemeinsame geprüfte Funktionen aus `install.sh` nach
  `scripts/install_common.sh` auslagern, statt zwei vollständige Installer zu
  pflegen. Release-Download/-Versionierung bleibt im normalen Einstieg unverändert.
- [ ] Dienstname, Installations-/Zustands-/Log-/Secretpfade, Dienstbenutzer,
  Installationslock, Port und Readiness-URL explizit auf die Testinstanz beziehen.
  Die vorhandenen festen Pfade/Portwerte im Installer vollständig nachverfolgen.
  Normale Defaults erhalten, Testmodus muss einen eigenen Namensraum verlangen.
  Bestehende fremde oder normale BrassClaw-Instanzen weder stoppen noch überschreiben.
- [ ] Dienst mit eigenem Zustand und minimal nötigem Zugriff starten. Zugriff über
  localhost plus Tunnel oder den ausdrücklich gewählten Testzugang; Tokens nur
  auf dem Host geschützt halten. Provider über den unterstützten API-/WebUI-/DB-
  Pfad konfigurieren, keine versteckte Provider-Datei oder parallele Kontenablage.
  Modellhost `192.168.10.171` unverändert lassen; dessen aktuelle Modelle vor
  modellabhängigen Fällen prüfen. Ausfall als fehlende Voraussetzung ausweisen.
- [ ] Pair-Staging, Integritätsprüfung und Original-/Versionsnachweis vor Start
  erhalten. Installationsmanifest bindet Instanz, Pfade, Unit und Paketidentität.
  Teilinstallation, fehlerhafte Readiness und unterbrochene Übergabe kontrolliert
  behandeln. Ein Binary-Rollback nach DB-Migration ist nur bei belegter
  Kompatibilität zulässig, sonst Zustand erhalten und Fehler melden.
- [ ] Gemeinsame sichere Uninstall-Primitiven nach `scripts/uninstall_common.py`
  extrahieren. Der normale `uninstall.sh` muss seinen bisherigen Standalone-
  Vertrag behalten: Hilfsdatei gegebenenfalls beim Packaging mitliefern oder
  selbstenthaltene Ausgabe aus derselben Quelle generieren; keine versteckte
  zusätzliche Laufzeitabhängigkeit einführen. Entsprechende Packaging-Aufrufer
  vor Änderung inventarisieren und im Board mit exakten Pfaden ergänzen.
- [ ] `uninstall-testsystem.sh` verwendet ausschließlich das geprüfte eigene
  Installationsmanifest. Kein globaler Wipe, keine breite Suche nach allen
  BrassClaw-Prozessen/-Daten, kein Löschen gemeinsam genutzter Pakete/Caches.
  Dry-run sowie explizites Keep-State/Wipe-Test-State unterscheiden; vor Entfernen
  tatsächliches Ende der eigenen Anwendung, Worker und PostgreSQL bestätigen.

#### Testserien, Aufbewahrung und Abnahme

- [ ] Einen installierten Stand für mehrere kompatible Produktfälle beibehalten.
  Pro Fall eigene fachliche Identitäten und nachvollziehbaren Ausgangszustand
  verwenden; auch Hintergrundworker und persistierte Settings berücksichtigen.
  Frische Installation, Cold-Start, Upgrade und Uninstall erhalten eigene Serien
  mit genau dem benötigten Ausgangsstand. Nicht jede API-Assertion neu installieren.
- [ ] Produktdaten und originale Zustände bis Ende der Serie beziehungsweise
  benannten Diagnose erhalten. Nur benötigte Logs/Ergebnisse und referenzierte
  Artefakte nach SP-02/SP-03 einsammeln, anschließend eigene disposable Dateien
  nach bestätigtem Prozessende freigeben. Keine vollständigen DB-Kopien mit
  Credentials als gewöhnliches Receipt archivieren.
- [ ] `scripts/test_testsystem.py` sowie Installer-/Uninstaller-Tests ergänzen:
  falsche Architektur/Hashes, gemischtes Pair, Pfadkonflikt, fremde Instanz,
  Parallel-Deploy, SSH-Abbruch, unklare Installation, fehlerhafte Readiness,
  Zustandserhalt, begrenztes Entfernen und inkompatibles Upgrade/Rollback.
  Kleine Ablaufprüfungen mit lokalen Hilfsprozessen beweisen keine Remote-Abnahme.
- [ ] Neue Skripte, gemeinsame Hilfsdateien und Tests im Scope-Classifier und
  bestehenden `installer`-Job von `.github/workflows/reborn-tests.yml` berücksichtigen.
  Testabhängigkeiten lokal verfügbar halten; CI verbindet sich nicht automatisch
  mit der privaten LAN-Maschine und benötigt keine dortigen SSH-Credentials.
- [ ] Ein echtes Linux-Testpaket installieren, Readiness und ausgewählte API-/
  PG-/Monty-Produktfälle ausführen; danach mindestens Zustanderhalt bei Restart
  und die gezielte Deinstallation prüfen. Echten Upgradefall nur mit bekanntem
  kompatiblem Vorgänger behaupten. Ergebnisse an konkrete Host-/Paketidentität binden.
- [ ] Gegen eine vergleichbare notwendige lokale Serie Gesamtzeit einschließlich
  Linux-Build, Transfer, Installation, Startup, Tests und Collection vergleichen.
  Zusätzlich lokale Entlastung und vermiedene wiederholte Startups erfassen.
  Nur nach tatsächlicher Coverage- und Nutzenprüfung weitere Fälle verlagern.

**Abnahme:** Der Supervisor kann einen exakten Entwicklungsstand als isolierte
Linux-Instanz installieren, mehrere echte Produktfälle ohne erneuten Testbuild
oder unnötiges Reinstall ausführen und Ergebnisse einmal einsammeln. Andere
Instanzen bleiben unberührt. Erforderliche interne und macOS-Prüfungen bestehen
weiter; keine vollständige Bob-/Plattformabnahme wird aus dieser Strecke abgeleitet.

## 5. Reihenfolge, Überprüfung und Abschluss

Reihenfolge: **SP-01 → SP-02/SP-03 → SP-04/SP-05 → SP-06 → SP-07**.
SP-08s Hostinventur und Policy-/Schnittstellenentwurf können nach SP-01 beginnen;
Deployment und Remote-Abnahme folgen erst auf die passenden SP-02/SP-03-
Schnittstellen und die explizite Policy-Anpassung. SP-07 schließt auch die
SP-08-Werkzeuge an CI und Dokumentation an.
SP-04 beginnt mit Diagnose und kann ohne Produktänderung enden. SP-06s Regeln
gelten bereits beim Aufbau der neuen Ablage. Die bestehende Grenze von höchstens
zwei implementierenden Paketchats und ein supervisor-eigener lokaler Cargo-Lauf
bleibt erhalten; nicht für jede Checkbox einen neuen Chat oder Build erzeugen.

- [ ] Erst kleine Python-/Shell-Regressionen der Werkzeuge ausführen; keine
  Cargo-/Modal-Compilation für reine Runner-Logik. Einen kleinen echten Subprozess
  und echte Dateisystemoperationen für Lifecycle/Cleanup prüfen.
- [ ] Danach die zusammenhängenden tatsächlich nötigen Rust-/Testsupport-Änderungen
  einmal gezielt kompilieren; bestehende Features, Profile und Lints des betroffenen
  Claims verwenden. Unveränderten Worker über verifizierte Eingänge wiederverwenden.
- [ ] Aus demselben Testartefakt kleine Fälle, dann betroffene echte PG-/Monty-
  Integrationsfälle ausführen. Gesperrte Folgefälle als gesperrt ausweisen.
- [ ] Den neuen Runner an einem notwendigen realen Bob-Batch anwenden. Einen
  Wiederholungsfall ohne relevante Eingangsänderung aus vorhandenem Binary
  ausführen und belegen, dass kein unnötiges Cargo gestartet wird.
- [ ] Vorher/nachher am gleichen vergleichbaren Umfang erfassen: Compilations,
  Compile-Zeit, Startup-/Qualifikationszahl, Ausführungszeit, retained eindeutige
  Binary-Bytes, temporäre Restbytes und physisch freier Platz je Volume.
  Die existierenden Runs als Baseline nutzen; keinen alten Stundenlauf allein
  für eine Benchmarkzahl wiederholen. Keine unbelegte Beschleunigungsquote behaupten.
- [ ] Sicherheit gegen unzulässiges Reuse, Cross-test-Zustand und voreilige Löschung
  muss bestanden sein. Jede weiterhin notwendige frische Startup-Prüfung bleibt
  sichtbar. Kleinerer Speicherverbrauch allein ist keine Funktionsabnahme.
- [ ] Die Remote-Produktstrecke nach SP-08 einschließlich isolierter Installation,
  wiederverwendetem Deployment, Ergebnisübergabe und gezielter Entfernung abnehmen.
  Den Aufbau in `docs/testsystem.md` beschreiben und verifizierte lokale Hostdaten
  bei Bedarf in der Git-ignorierten `LOCAL_TEST_ENV.md` aktualisieren.
- [ ] Abschluss im bestehenden Paketboard und Implementierungsindex mit einem
  kanonischen Nachweis vermerken; hier Checkboxes erst mit jeweiligem Nachweis setzen.

Fertig ist der Plan, wenn neue Läufe den kanonischen Runner verwenden,
zusammenhängende Änderungen gebündelt prüfen, unveränderte Artefakte korrekt
wiederverwenden, beendete temporäre Kopien zuverlässig freigeben und keine
unnötigen Binärduplikate sammeln. Erforderliche echte Integrationsprüfungen und
Produkt-Approval-/Retention-Verträge müssen dabei vollständig erhalten bleiben.
Die zusätzliche Linux-Produktstrecke muss denselben ausgewählten Entwicklungsstand
nachvollziehbar prüfen und über den bestehenden Orchestrator koordiniert sein.
