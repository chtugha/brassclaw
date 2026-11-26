> **Current scope / source correction — 2026-11-26 (F186):** Norm access: current component guides, development policy and repair-queue override govern this introduction. Exact calls for the E4 read-only gap are prepare_original → reconcile_committed_runtime_locked before the read-only transaction, not a fictional prepare_reconcile. pg_pure_component_approval.rs has record_pure_component_approval under cfg(test) and a separate record_qualified_shipped_approval; do not claim a general production approval writer from the test helper. Current support: [implementation-status.md](docs/implementation-status.md).

# Path to V3.50 — Neue Entwicklung verbindlich multiplattformfähig

Stand: 2026-11-16. **Umsetzungsplan; alle Schritte offen.** Dieses Dokument
plant die Einführung verbindlicher Entwicklungs- und Freigaberegeln. Es belegt
keine bereits angeschlossene Durchsetzung, Plattformunterstützung oder Freigabe.
Quellenabgleich: lokaler Arbeitsstand bei HEAD
`1932193463c28bde2aa504f63223fbd9833c1a8a` einschließlich bereits vorhandener
anderer Änderungen. Erstellungs- und Auditauftrag verändern ausschließlich
diesen Plan, nicht die darin vorgesehenen Vorgaben, CI oder Runtime.
Gesamtreview am 2026-11-16 zusätzlich gegen HEAD
`985f94d930655400fb2a454a6f8807e2cf7a3366`: die acht nachverglichenen Quellen
(drei CI-/Releaseworkflows, `component_deployment.rs`, `authored_monty_catalogue.rs`,
`pg_pure_component_approval.rs`, ProductWorkflow-`recipes.rs` und Entwicklungspolicy)
haben gegenüber der Erstellungsbasis keinen committed Diff.
Lokale Änderungen und ihre Claimrelevanz vor Umsetzung weiterhin abgleichen.

## Ziel, Geltung und Verhältnis zu bestehenden Plänen

Ab Einführung der Regeln wird jede neue fachlich universelle Funktion für
Linux, macOS und Windows entworfen und im zugesagten Umfang nachgewiesen.
Bestehende Plattformlücken werden erst geschlossen, wenn ein konkreter neuer
oder geänderter Produktpfad sie benötigt. Neue Arbeit darf solche Lücken weder
verdecken noch zusätzliche vermeidbare Plattformbindung schaffen.

Maßgeblich sind [AGENTS.md](AGENTS.md), die
[Entwicklungspolitik](docs/development-policy.md), [recipe.md](recipe.md),
[skills.md](skills.md), [tools.md](tools.md), [toolskills.md](toolskills.md),
[simplified_v3.md](simplified_v3.md) und
[path_to_v3.5.md](path_to_v3.5.md). Dessen
[Sempai-Vertrag](docs/plans/sempai_v3.5.md) und
[Connections-Vertrag](docs/plans/simplify_connections_v3.5.md) bleiben bindend.
Der [Implementierungsstatus](docs/implementation-status.md) benennt vorhandene
Unterstützung und ihre Grenzen, nicht automatisch die Zielarchitektur als umgesetzt.

Dieser Plan führt die Arbeitsweise für neue Entwicklung ein.
[path_to_V3.51.md](path_to_V3.51.md) bleibt der getrennte Plan für umfassende
Bestandsmigration und vollständige native Produktpakete. Seine bestehende
Priorität als letzter Umsetzungsplan wird nicht geändert. Ein benötigter
V351-Teil wird einmal im vorhandenen Owner erledigt und in beiden Plänen
referenziert, nicht doppelt implementiert. Die Veröffentlichung von V3.50
startet weder V3.51 noch andere offene Implementierung automatisch.

**Universell** bedeutet dieselbe zugesagte fachliche Ergebnis-, Fehler-, Effekt-
und Sicherheitssemantik auf den festgelegten Zielen bei erfüllten deklarierten
Voraussetzungen. Absolute Pfade, native Diagnoseformulierungen und Binärbytes
dürfen unterschiedlich sein. **Spezifisch** bezeichnet einen fachlich oder
technisch ausdrücklich begrenzten Auftrag, etwa Windows-Credentialverwaltung
oder eine ausdrücklich bestellte Bash-Aufgabe. Ein nativer Adapter darf
spezifisch sein, während seine gemeinsame Schnittstelle universell ist.

Eine bestehende Implementierungslücke, fehlende Testhardware oder Aufwand allein
ist kein Grund, eine universelle Funktion als spezifisch umzubenennen. Eine
bewusste Einschränkung des beauftragten Produktumfangs muss ausdrücklich
feststehen und im normalen Scope-/Reviewweg dokumentiert sein; die Entwicklung
darf sie nicht stillschweigend erfinden. Dies ist keine neue technische
Berechtigung oder zusätzliche Komponenten-Human-Q2.

| Fall | Verbindliche Behandlung |
| --- | --- |
| Neue Fähigkeit, neues Tool, Skill, PythonCode, Recipe oder Variante | Vor Umsetzung Geltung, Voraussetzungen, Reuse und Zielnachweise bestimmen; universell ist der Regelfall. |
| Neue Infrastruktur, Adapter, API/WebUI-Funktion, Build-/Installationsintegration oder neue Abhängigkeit | Dieselben Zielanforderungen im tatsächlichen Owner prüfen; fehlende fachliche Workflows nicht künstlich als Skill/Recipe darstellen. |
| Erweiterung, Refactoring, Dependencyupgrade oder Reparatur bestehenden Verhaltens | Geänderten Vertrag und betroffene Caller prüfen; keine neue Plattformregression oder unnötige OS-Bindung. Benötigte bestehende Lücken gezielt schließen. |
| Unveränderte Altkomponente oder reine Text-/Formatkorrektur | Keine pauschale Migration oder erneute Laufzeitqualifikation; bisherige Geltung bleibt erhalten. Neue Verbraucher erben keine unbelegte Universalität. |
| Bewusst spezifische Funktion | Genaue Ziel-/Shell-/ABI-Geltung nennen und belegen; verfügbare gemeinsame Primitive trotzdem wiederverwenden. |

Die Regeln binden Repositoryentwicklung und die unterstützten Authoring-/
Deploymentpfade, einschließlich agentisch erzeugter Komponenten. Dokumentation
allein erzwingt keine Runtimevalidierung. Fehlende strukturierte Verträge und
Writer/Reader sind bei konkretem Bedarf Implementierungsarbeit im bestehenden
Owner, keine Erlaubnis zu einem weiteren Genehmigungs- oder Katalogdienst.
Ein neuer Consumer eines alten Vertrags muss dessen tatsächliche Geltung prüfen.
Eine reine Erhaltungsreparatur macht dagegen nicht automatisch die gesamte
Altkomponente universell: bisherigen Scope sichern und neu eingeführtes Verhalten
bewerten. Änderungen an Prosa, Schemas, Abhängigkeiten oder Builddaten können
wirksame Komponentenbytes ändern und sind nicht allein wegen ihrer Dateiendung
eine qualifikationsfreie Textkorrektur.

### Eindeutige Begriffe und Abschlussentscheidungen

Die feste Sollmatrix aus V350-01 ist für neue universelle Funktionalität der
Referenzumfang. „Zugesagte Ziele“ darf nicht nachträglich nur die bereits grünen
Zellen bezeichnen. Eine deklarierte Voraussetzung ist eine prüfbare technische
oder externe Anforderung des Vertrags, kein Ersatz für eine fehlende eigene
Implementierung. Der Ausfall eines benötigten Providers ist beispielsweise eine
Runtimevoraussetzung; ein nicht gebauter Pflichtadapter ist eine Umsetzungslücke.

| Entscheidung im vorhandenen Paketnachweis | Präzise Bedeutung |
| --- | --- |
| Universell abgenommen | Der benannte Komponenten-/Workflow-/Produktumfang erfüllt die Sollmatrix und seine erforderlichen Gates. Nur dieser genaue Umfang darf so veröffentlicht/aktiviert werden. |
| Spezifisch abgenommen | Der von Anfang an bestimmte oder ausdrücklich geänderte Auftrag ist begrenzt und für genau diese Ziele belegt. Keine allgemeine Multiplattformfreigabe. |
| Offen / blockiert | Ein erforderlicher Vertrag, Adapter, Reader, Nachweis oder Runner fehlt. Vorbereiteter Code/Draft ist keine Freigabe; betroffene universelle Veröffentlichung bleibt gesperrt. |
| Nicht betroffen | Eine bestimmte Prüfung ist für den tatsächlich unveränderten oder technisch unabhängigen Teil nicht erforderlich; Begründung und weiter gültiger Beleg sind genannt. Das ist kein bestandener Test. |

Diese Begriffe sind Reviewentscheidungen, keine neuen DB-Statuswerte,
Routingoutcomes, CLI-Optionen oder Runtime-API-Felder. Ein Implementierungsschritt
darf nur bei erfüllter eigener Abnahme abgeschlossen werden. Die Feststellung
einer offenen Lücke schließt deren Implementierung oder Zielabnahme nicht ab.

Code darf vor Zielabnahme nur integriert werden, wenn die geltenden Repository-
und Paketgates erfüllt sind und er keine unqualifizierte Produktaktivierung oder
Auslieferung auslöst. Besonders bei kanonischen Seeds, Featuredefaults und
automatischer Katalogaufnahme ist Inaktivität nachzuweisen. Einen zusätzlichen
Feature-/Rollen-/Approvalmechanismus allein für diese Trennung nicht einführen.

Im vorhandenen Arbeits-/PR-/Reviewnachweis werden je Paket gemeinsam festgehalten:

- abgegrenzter neuer oder geänderter Vertrag und Einstufung als universell,
  spezifisch oder reine Bestandserhaltung;
- konkrete Sollmatrixzeilen, Feature-/Benutzer-/Dienstkontext und die Ebene
  der Aussage: Komponente, Workflow oder vollständiges Produkt;
- wiederverwendete Komponenten/Adapter, relevante transitive Abhängigkeiten,
  technische Voraussetzungen und gegebenenfalls genau fehlende Operationen;
- zuständiger vorhandener Owner je Lücke, Abhängigkeiten, erforderliche
  Artefakt-/Versions-/Approval-/Readeränderungen und betroffene Consumer;
- passende ursprüngliche oder neue Belege mit Source/Artefakten, Ziel und
  tatsächlich ausgeführten Cases, Ergebnis, Reusebegründung und offenen Grenzen;
- vorhandene Stop-/Freigabestelle für Integration, Komponentenaktivierung
  und Zielveröffentlichung, soweit jeweils betroffen, sowie Abschlussentscheidung.

Das ist der Mindestinhalt eines bestehenden Nachweises, kein vorgeschriebener
neuer Bericht pro Helper, keine neue Registry und kein doppeltes Evidenceformat.
Ändern sich Scope, Abhängigkeiten, Target, Artefakt oder Vertragsbedeutung,
vor Abschluss die Betroffenheit und Gültigkeit der Belege erneut bestimmen.
Dabei den tatsächlich geprüften Ursprung unverändert angeben. Ein Beleg eines
früheren Commits darf bei nachgewiesen unveränderten relevanten Eingaben weiter
gelten; er wird nicht zu einem auf dem neuen Commit ausgeführten Test umetikettiert.
Die Reviewentscheidung muss den Zusammenhang zum neuen Stand ausdrücklich
herstellen. Geänderte eingebettete Inhalte, Compiler-/Feature-/Targetdaten oder
wirksame Workflow-/Parserlogik sind relevante Eingaben, keine bloße Prosa.

## Unveränderte v3-/v3.5-Grenzen

- Neue Fähigkeiten beginnen mit einem Recipe-/Reuseentwurf: bestehende
  Varianten, Skills, ToolSkills und PythonCode prüfen. Recipes/PythonCode
  besitzen Fachentscheidungen, Datenumformung und Abschluss; Rust besitzt
  technische Primitive, Integrität, Transport, Kernelautorität und Effektcustody.
  Ein Wrapper um einen fachlichen Rust-Workflow ist keine Architekturkonformität.
  Technische Datenverarbeitung wie Protokollserialisierung, Schema-/Checksumprüfung,
  sichere Pfadauflösung und SQLabbildung darf in ihrem Rustowner bleiben. Das ist
  keine fachliche Transformation und braucht keinen künstlichen Pythonworkflow.
- Eine Skill-Nutzung besteht aus Prosa und ausdrücklich assoziiertem
  preloadbarem Code mit Exporten, rekursiven Verträgen und Abhängigkeiten.
  Preload bleibt effektfrei; mutable Daten bleiben task-/attempt-/invokationsisoliert.
  Pure PythonCode braucht keine künstliche Toolbindung oder Zero-Tool-Skill.
- Ein UUID pro Komponentenschritt, passende ToolSkill-/Ausführungspaare,
  unabhängige Toolaufrufe in getrennten Schritten; nur die dokumentierte direkte
  Abhängigkeitsausnahme verwenden. Tatsächliche Runnerunterstützung prüfen,
  keine neuen Recipe-JSON-Felder aus Planbegriffen ableiten.
- Ein kohärenter freigegebener Katalog für Match und Assembly; exakte
  Revisionen, Exporte, Assoziationen und native Artefakte am Taskstart pinnen.
  Keine Latest-Nachwahl, kein stiller älterer Vertrag oder Ersatzartefakt bei
  Zielinkompatibilität. Nur echtes No-Match führt zu Tier 2.
  Neue Tasks verwenden die neuesten aktivierten freigegebenen Revisionen nach
  dem bestehenden Auswahlvertrag; inkompatible neueste Verträge nicht durch
  ältere ersetzen. Veränderliche technische Voraussetzungen vor betroffenem
  Dispatch erneut prüfen. Ihr Wegfall ist ein technischer Fehler des aktiven
  Pfads, kein Anlass für Matcherentfernung oder erneute No-Match-Routung.
- Ein globaler supervisierter Monty-Root mit den vorhandenen kontrollierten
  Childpfaden. Kernelpolicy gilt live für alle Versionen/Aliasse derselben
  Toolidentität. Plattformmetadaten, Binding, Approval und Claims erteilen
  keine Toolpermission; keine neue Rollenprüfung oder Approval-Lease ergänzen.
  Operatorauthentisierung, externe Protokollauthentisierung, Origin-/CSRF-,
  Netzwerk- und Secretgrenzen erhalten. Native OS-Accounts/ACLs sind technische
  Voraussetzungen, keine neu einzuführenden Produktrollen.
- Bestehende PG-/TLS-/Pool-, Transport-, Secret-, Admission- und Settingsowner
  wiederverwenden. Kein Parallelbroker, Plattform-Orchestrator oder universelles
  Recoveryledger. Neue gemeinsame Konsolidierungsabstraktionen brauchen zwei
  echte semantisch passende Consumer; fehlende Primitive dürfen einen haben.
- Limits bleiben revisionsgeprüft und mit tatsächlichem Effective-/ACK-Zustand
  sichtbar; unabhängige Uhren und technische Grenzen nicht zusammenlegen.
  Tokenbudgets bleiben standardmäßig deaktiviert; keine neuen Plattformquoten.
- Bestätigte Effekte nie wegen späterer Fehler wiederholen. Intent/Zähler,
  Originalargumente, Outcome und Claims über unterstützte Wait-/Recoverypfade
  bewahren. Unbekannte Completion bleibt ungeklärt; Timeout/Leaseablauf erlaubt
  kein blindes Replay. Ohne belegten Fortsetzungsvertrag bleibt stop-only gültig.
  Unterstützte Retries brauchen deklarierte geeignete Outcomes und belegte
  Read-only-/dauerhafte Deduplikation; positive Counts einschließlich Erstaufruf
  über Wait/Reclaim erhalten. Prozessende oder Reviewentscheidung ersetzt keine
  native Outcome-/Accountingfreigabe.
- Shipped Qualifikation erfolgt vor Provisioning; Installation, Neustart und
  Upgrade übernehmen die exakten kanonischen Nachweise ohne neue Q1-/Behavior-
  Fixtures oder installierte Human-Q2. Eigene installierte Änderungen behalten
  authored Q1/Behavior/Human-Q2. Alte Records, Overrides und Task-Pins erhalten.
  Shipped Transfer gilt nur für exakt kanonische Definitionen und den belegten
  Ziel-/Artefaktumfang; ein neuer OS-Adapter erbt keine unbelegte Qualifikation.
  A-Skill und implementierender Code bilden ein funktionales Reviewsubject bei
  getrennten unveränderlichen IDs. Unveränderte kompatible Consumer behalten
  ihre Freigaben; S hält weiterhin den exakten qualifizierten Nutzungsnachweis.

## Schritte zur Einführung

### V350-01 — Verbindlichen Einführungspunkt und Zielumfang festlegen

- [ ] Den Einführungspunkt der Entwicklungsregel in der Entwicklungspolitik
  mit Datum/Revision festhalten. Die Regel gilt danach für neu begonnene Pakete
  und neu beauftragte Erweiterungen laufender Pakete. Bereits laufende Arbeit
  auf tatsächlich neue Risiken prüfen; keine rückwirkende Totalmigration auslösen.
  Regeln mit V350-02 sowie einem benannten vorhandenen Review-/Freigabepfad
  aus V350-08 verbindlich anschließen. Falls automatische Prüfung noch fehlt,
  die gezielte Reviewpflicht und offen bleibende Zielveröffentlichung explizit
  festhalten; keine fertige automatische Durchsetzung behaupten. Vorhandene
  technische Approval-/Publikationsprüfungen dadurch nicht ersetzen.
  Einführungspunkt ist die gemeinsam verfügbare Revision von Regel und benanntem
  Mindest-Reviewweg, nicht das Datum dieses Plans. V350-09 überprüft anschließend
  die echte Anwendung. Das erste Paket darf vorher entworfen werden; seine
  Zielabnahme erfolgt unter den angeschlossenen Regeln und erforderlichen Gates.
  Kein zyklisches Warten auf einen bereits abgeschlossenen Einführungsbeleg
  als Voraussetzung für dessen erste reale Anwendung.
- [ ] Eine Sollmatrix für Linux x86_64 GNU, macOS ARM64/x86_64 und Windows
  x86_64 MSVC mit OS-/ABI-/Runtimegrenzen, Feature- und Benutzer-/Dienstkontext
  erstellen. Weitere Architekturen nur mit ausdrücklich bestimmtem Zielumfang.
  Belegte Unterstützung und geplante Ziele je Zeile getrennt halten.
  Je Matrixzeile gemeinsamen Mindestvertrag, erlaubte OS-/ABI-Versionen,
  benötigte native Fähigkeiten und zulässige Kontextabhängigkeiten nennen.
  Eine Voraussetzung darf nicht nur umformulieren, dass die neue universelle
  Funktion beispielsweise allein auf Unix verfügbar ist. Unbekannt bleibt
  unbekannt, nicht implizit kompatibel; Emulation eigens ausweisen.
- [ ] Gesamtprodukt, wiederverwendbare Komponente und native Implementierung
  unterscheiden: portable Pure-Logik belegt weder ein vollständiges Windows-
  Produkt noch die Verfügbarkeit der gesamten Runtime auf Windows.

**Owner:** vorhandene Architektur-/Entwicklungspolicyowner, B1/B2/B3 für ihre
Verträge. **Abnahme:** eindeutiger Geltungsbeginn, Zielmatrix und Scopeentscheidung
ohne Rückdatierung oder pauschale Behauptung vorhandener Plattformunterstützung.
Alle vier initialen Targetzeilen nennen OS-/ABI-/Kontextgrenzen und ihre offenen
Produktlücken; unbekannte Mindestversionen vor der jeweiligen Zusage festlegen.
Die verbindliche Ausarbeitung erfolgt nach V350-01a bis V350-01d unten;
die Matrix ist nicht allein durch diese Anforderungsliste fertiggestellt.

### V350-02 — Vorgaben und Authoring-Anleitungen konsistent anschließen

- [ ] Die neue Regel in `AGENTS.md`, Entwicklungspolitik, den vier oben
  verlinkten Komponentenguides und den bestehenden Bob-Plänen verankern.
  Einheitliche Begriffe verwenden; eine normative Bedeutung, keine divergenten
  plattformspezifischen Gegenarchitekturen schaffen.
- [ ] Relevante Lehr-/Authoringquellen und die vorhandene
  [Reborn-Entwicklungsanleitung](.agents/skills/reborn-feature/SKILL.md)
  gezielt synchronisieren. Ihre vorhandenen Kopier-/Synchronisierungsregeln
  beachten; keine neue parallele Skill- oder Richtlinienfamilie erzeugen.
- [ ] Die vorhandene [PR-Vorlage](.github/pull_request_template.md) um einen
  knappen Plattformabschnitt ergänzen: Geltung, betroffene Ziele, Nachweise und
  gegebenenfalls genaue Lücke mit Owner. Dieser Abschnitt ersetzt kein Review.
  Direkte Commits, Paketintegration und installierte Komponentenänderungen
  erhalten den entsprechenden Nachweis über ihren bestehenden Arbeits-/
  Deploymentweg; eine PR ist dafür nicht zwingend und keine Umgehungsgrenze.
  Die aktuelle Vorlage enthält pauschale Build-/Lintcheckboxen. Den neuen
  Abschnitt an der Entwicklungspolitik ausrichten, keine zusätzlichen
  Blankettests oder automatischen Aussagen über erfolgreiche Checks erzeugen.
  Tatsächliche Authoringvorlagen, eingebettete Anleitungen und kanonische
  Konstruktoren für betroffene Definitionen identifizieren und gezielt anpassen.
  Die neue Anleitung über den vorhandenen Upgradeowner ausliefern; allein eine
  Host-Skillkopie erreicht keinen installierten Komponentenautor.
- [ ] Authoring und erzeugte Anleitungen dürfen nur tatsächlich unterstützte
  Formate/Felder lehren. Falls ausführbare kanonische Inhalte geändert werden,
  deren neue unveränderliche Revision und exakte Auslieferungsnachweise beachten.
  Nicht nur ausführbare Pythonbytes betrachten: geänderte eingebettete Guides,
  Prosa-/Interface-/Assoziationsdefinitionen können die Paket-/Komponentenidentität
  beeinflussen. Unveränderte passende Nachweise weiterverwenden; historische
  Records weder neu etikettieren noch auf geänderte Bytes übertragen.

**Owner:** vorhandene Dokumentations-/Authoringowner; B1/B2 für Schemaaussagen.
**Abnahme:** konsistente Vorgaben und Beispiele, geprüfte Links/Kopien, keine
Behauptung einer bereits implementierten Plattformspalte oder Runtimeprüfung.

### V350-03 — Plattformprüfung an den Beginn jedes neuen Pakets setzen

- [ ] Im bestehenden begrenzten Arbeitsentwurf erfassen: fachlicher Vertrag,
  universelle/spezifische Geltung, Zielmatrix, vorhandene Komponenten/Adapter,
  benötigte technische Fähigkeiten, betroffene Caller und passende Nachweise.
  Relevante Cratevorgaben lesen; keine Vollinventur des ganzen Repositories.
- [ ] OS/Architektur/ABI und tatsächliche Ausführungsumgebung von Buildhost und
  Agentidentität unterscheiden. Vorhandene technische Adapter nutzen; fehlt
  eine vertrauenswürdige Auswahl-/Erkennungsbasis, genau diese Voraussetzung
  im zuständigen Runtime-/B2-Owner ergänzen, bevor davon abhängig dispatcht wird.
- [ ] Jede neue native Abhängigkeit auf alle zugesagten Ziele, Laden/Verteilung,
  Lizenz und Benutzer-/Dienstkontext prüfen. Ein erfolgreiches Cargo-Build oder
  ein Paketname belegt weder native Verfügbarkeit noch vollständige Registrierung.
  Den gesamten für das neue Verhalten relevanten transitiven Pfad prüfen,
  einschließlich Pure-Hilfen, Bindings und ausgelieferter nativer Bibliotheken.
  Gemeinsame semantische Zusagen auf alle Zielimplementierungen beziehen;
  keine unabhängigen Produktkopien oder redundanten UUIDs/Recipes allein wegen
  eines anderen OS. Erforderliche unveränderliche Nachfolger oder eigenständige
  fachliche Verträge erhalten ihre notwendigen Identitäten nach den Guides.
  Eine neue einzelne Skill-Nutzung braucht kein eigens erfundenes Recipe:
  Usage-/Funktionsvertrag und unterstützten Review-/Consumerweg entwerfen.
  Recipes für tatsächliche Workflows und gesondert qualifizierte MCP-Commands
  bleiben davon getrennt.
- [ ] Die folgende Entscheidung vor Implementierung dokumentieren:

  | Befund | Folge |
  | --- | --- |
  | Vorhandener Vertrag und belegte Adapter passen | Wiederverwenden, geänderte fachliche Kanten prüfen. |
  | Bestehende Lücke wird konkret gebraucht | V350-05 im selben fachlichen Owner auslösen. |
  | Fachlich notwendige spezifische Nutzung | Engen Scope ausdrücklich begründen und zulässige Plattformen prüfen. |
  | Fehlende Nachweise oder Runner | Betroffene Freigabe offen lassen, konkrete Beleglücke benennen; keinen grünen Skip. |

**Owner:** jeweiliger Feature-/Infrastrukturowner. **Abnahme:** nachvollziehbarer
Reuse-/Plattformentscheid; notwendige Rustarbeit ist technisch begründet und
verlagert keinen fachlichen Workflow in einen Adapter.

### V350-04 — Neue Implementierungen ohne vermeidbare Plattformannahmen bauen

- [ ] Pfade über vorhandene Adapter auflösen; Daten/Cache/Konfiguration und
  vertrauenswürdige Programme unterscheiden. Virtuelle `ScopedPath`-/`VirtualPath`-
  Grammatik erhalten, keine Maschinenpfade als Komponentenannahme speichern.
  Programm-/Workerauflösung nicht durch untrusted PATH- oder Taskauswahl ersetzen.
- [ ] Neue universelle Workflows verwenden typisierte Tools statt implizitem
  Bash/Unix. Explizite Shell-Aufträge deklarieren Shell-/Versionsanforderungen
  und bleiben Tier 1. Daten bleiben typisiert, nicht als Code interpoliert.
- [ ] Benötigte Datei-, Prozess-, Secret- und Paketgarantien konkret festlegen;
  Unterschiede hinter den bestehenden nativen Adaptern erfüllen. Keine stillen
  schwächeren Ersatzoperationen, leeren Pflichtarchive oder Erfolgs-No-ops.
  Pfad-/Dateiverträge beziehen sich auf tatsächliche Dateisystemfähigkeiten,
  nicht nur OS-Namen: Ersetzen, Atomarität, Locking, Symlink-/Reparse-Auflösung,
  Unicode-/Caseverhalten und Cross-Volume-Grenzen im betroffenen Umfang prüfen.
  Master-Key-Neubindung darf vorhandene verschlüsselte Daten nicht unlesbar
  machen. Unterstützung einer OS-Version allein belegt diese Garantien nicht.
- [ ] Shared PG-/TLS-/Pool- und Lifecyclemechanik erhalten; keine OS-spezifische
  NoTls-Ausnahme oder automatische SQL-Wiederholung nach ACKverlust. Prozesse
  und Ressourcen nativ begrenzen; bloße Überwachung ist keine Sandbox.
- [ ] Neue fachliche Transformationen und Entscheidungen als kleine wiederverwendete
  PythonCode-Exporte gestalten; native Implementierungsdetails bleiben im
  zuständigen Host-/Kernel-/Persistenzowner, nicht im Frontend oder Skilltext.
  Pure Steps benötigen ihre eigene unterstützte Approvaldeckung, nicht bloß
  Zugehörigkeit zur Closure einer Skill-Nutzung. Eine universelle Tier-0-
  Einstufung durch tatsächliche Ausführung ohne Modellaufruf belegen;
  Shell-/Subagent-Workflows bleiben Tier 1. Branch-/Itemsteuerung bleibt bei
  Monty; fehlen qualifizierte Flow-/Occurrencepfade, diese im vorhandenen
  Owner ergänzen oder das betroffene Verhalten offen lassen.

**Owner:** betroffene Komponenten-/Adapterowner, B3 für Runtimeanschluss.
**Abnahme:** geänderte Methoden/Exporte erfüllen die v3-Rollen und den gemeinsamen
Vertrag; gezielte Negativfälle decken neue Plattformannahmen und Effektunsicherheit ab.

### V350-05 — Bestehende Lücken ausschließlich bei konkretem Bedarf schließen

- [ ] Bedarf durch einen tatsächlichen neuen/geänderten Caller, zugesagtes Ziel
  und benötigte Operation belegen. Lücke im vorhandenen Paket-/Status-/Ownerplan
  mit Istgrenze, betroffenem Vertrag und konkretem Abschlusskriterium festhalten;
  keinen neuen Issue-, Katalog- oder Scheduler-Dienst einführen.
- [ ] Kleinsten vollständigen zusammenhängenden Pfad reparieren: erforderliche
  Primitive/Adapter, Registrierung/Binding, persistierte Auswahl, Aufrufer und
  native Belege. Eine Stubfunktion oder nur kompilierender Plattformzweig genügt
  nicht. Gemeinsame Consumer des geänderten Vertrags auf Regression prüfen.
- [ ] Zusammenhängende Voraussetzungen mit erfassen. Benötigt ein neuer
  Windows-Pfad den Master-Key oder Embedded PostgreSQL, gehören notwendige
  Keychain-/Paket-/Lifecycleteile dazu; das Problem nicht auf Laufzeit verschieben.
  Dies kann größer als ein kleiner Adapterpatch sein und ist ehrlich zu begrenzen.
- [ ] Nur betroffene Teile aus V3.51 übernehmen und dort auf den einen Owner/
  Beleg verweisen. Unbenötigte Altkomponenten und unverwandte Plattformlücken
  bleiben offen. Sicherheits- oder Datenintegritätsfehler werden durch diese
  Aufschubregel nicht von bestehenden Reparaturpflichten ausgenommen.
- [ ] Ist der benötigte Pfad noch nicht vollständig, die davon abhängige
  Zielveröffentlichung blockieren. Unabhängige akzeptierte Arbeit darf vorbereitet
  werden; beauftragte Universalität nicht ohne Scopeentscheidung verkleinern.
  Merge oder Retention eines inaktiven Drafts ist keine Produktaktivierung.
  Kein Pflichtartefakt durch einen Stub oder einen OS-Skip ersetzen, um den
  Gesamtbuild grün zu halten; echte unabhängige Pakete getrennt belegen.

**Owner:** bestehender Subsystemowner, koordiniert vom betroffenen Featurepaket.
**Abnahme:** Lücke für den konkreten Vertrag geschlossen und am echten Caller
belegt; keine unbeauftragte Bestandsmigration und keine doppelte Implementierung.

### V350-06 — Zielbezogene Nachweise in vorhandene Tests und CI integrieren

- [ ] Bestehende Test-/CI-Pfade um die für neue Änderungen erforderlichen
  Matrixzellen erweitern. Keine vollständige Windows-Releasepipeline oder neue
  Testplattform als pauschale Voraussetzung für eine reine portable Komponente.
  Umgekehrt darf ein Komponententest keine fehlende Produktintegration ersetzen.
- [ ] Fachliche portable Logik auf den zugesagten Zielen mit demselben Vertrag
  prüfen; native Fähigkeiten auf dem jeweils echten OS/ABI nachweisen. Neue
  Betriebssystemadapter brauchen passende echte Tests; Mocks und Crossbau allein
  belegen keine Keychain-, Filesystem-, Prozess- oder Sandboxgarantien.
  Jede zugesagte Architektur-/ABI-/Featurezelle passend belegen. Ein macOS-
  ARM64-Lauf deckt x86_64 nicht automatisch ab. Derselbe fachliche Vertrag
  verlangt nicht identische Binärdateien oder exakt dieselben OS-Testbefehle.
- [ ] Unveränderte gültige Nachweise im belegten Umfang wiederverwenden; kein
  erneuter Vollbuild für jede Textänderung. Fehlende Runner, übersprungene Cases
  und eingeschränkte Testumgebungen sichtbar als offene Beleglücke behandeln.
- [ ] Für jeden neuen Produktpfad die passende Ordinary-/Admission-/Kernel-/
  Monty-/API-/WebUI-Integration im zugesagten Umfang prüfen. Pure Bibliothekslogik
  darf isoliert belegt sein; das ist keine Aktivierung eines vollständigen Workflows.
- [ ] Source, Features, Toolchain, Ausführungsplattform und genaue Artefakte
  im Beleg erfassen. Lange lokale Prüfungen über bestehende Screen-, Lock-,
  Target- und Ressourcenregeln betreiben. Für Remoteprüfungen geltende Umgebung,
  Skill-, Aktivierungs- und Kostenregeln beachten; dieser Plan startet keine.
- [ ] Changefilter, `if`-Bedingungen, Featureauswahl, `full_validation` und den
  tatsächlichen Ausführungsschritt vorhandener Jobs prüfen: Workflowname und
  Windows-Matrixzeile allein belegen keinen Lauf der benötigten Tests. CI muss
  für den betreffenden Pakettyp die erforderlichen Cases ausführen oder die
  Abnahme ausdrücklich offen lassen. Ein nicht ausgeführter Job gilt nicht
  als Plattformbeleg; das ist von zulässigem begründetem Nichtbetroffensein zu trennen.
  Technische Coverage in vorhandenen Jobs ergänzen, nicht mittels frei behaupteter
  Required-Check- oder Branchschutzkonfiguration. Native Secretstoretests nur
  in einem geeigneten isolierten Testkontext, nie gegen persönliche Keychains.

**Owner:** vorhandene Test-/CI-/Buildowner und betroffene Featureowner.
**Abnahme:** die Prüf-/Auswahlregeln sind für den benannten Pakettyp verbunden;
für eine konkrete Zielabnahme hat jede erforderliche Zelle echte passende
Belege. Fehlen diese, bleibt genau diese Paket-/Zielabnahme offen und wird
nicht als abgeschlossene Validierung gezählt. Übernommene Nachweise behalten
ihre tatsächliche Herkunft. Bloßes Auflisten gewünschter Tests genügt nicht.
Konkrete CI-Anschlüsse und Negativfälle stehen unter V350-E1/E2/E7.

### V350-07 — B1/B2-Gates und strukturierte Verträge bei Bedarf erweitern

- [ ] B1 prüft fachliche Geltung und echte native Herkunft; B2 prüft die
  kohärente kompatible Auswahl und pinnt tatsächliche native Artefakte.
  Dies sind Ergänzungen bestehender Owner, kein Plattform-Zertifikatsdienst.
- [ ] Zunächst die tatsächlich vorhandenen Contracts/Writes/Reader prüfen.
  Geltungsangaben im Entwicklungsreview sind keine bereits vorhandenen
  persistierten Komponentenfelder. Falls maschinelle Auswahl solche Metadaten
  braucht, gemeinsam versioniertes Format, Migration und alle Consumer verbinden.
- [ ] Fehlende/unbekannte Herkunft nicht als universell interpretieren. Legacy-
  Records behalten ihre Bedeutung; neue Definitionen/Nachweise als unveränderliche
  Nachfolger. Neue Profile erst nach vollständigem relevantem Reader-Cutover
  publizieren; aktive Workflows nicht heimlich aus Matching herausfiltern.
- [ ] Pure Approval, Skill-/Code-Review, Tool-/ToolSkill-Voraussetzungen, A und
  exakte S-Nutzung getrennt halten. Keine Wiederzulassung durch ungeprüfte
  Labels oder eine bloße Dependencyclosure. Approval bleibt unabhängig von
  aktueller Kernelpolicy und tatsächlicher technischer Verfügbarkeit.
- [ ] Für neue auswählbare Zielprofile alle betroffenen Writer/Serializer/
  DB-Constraints und Ordinary-/Private-/Child-/Wait-/Resume-/Prefix-/MCP-/
  Deploymentreader inventarisieren. Nur tatsächlich betroffene Leser ändern,
  aber keinen übersehenen Leser als implizit kompatibel behandeln. Ohne
  benötigte strukturierte Unterstützung keine entsprechende Runtimegeltung
  aus Reviewtext ableiten. Fachliche Reviewentscheidungen bleiben in den
  vorhandenen qualifizierten Workflows; Rust authentisiert Fakten und Writes.
  Notwendige fachliche Reviews außerhalb normaler Startupausführung nichtzirkulär
  durchführen. Eine neue Plattformprüfung darf nicht den unqualifizierten Graphen
  voraussetzen, dessen Qualifikation sie erst herstellen soll.

**Owner:** [B1](Repair_bob_1_v3_at_k3.md) und
[B2](Repair_bob_2_v3_at_k3.md); [B3](Repair_bob_3_v3_at_k3.md) liefert native Fakten.
**Abnahme:** betroffene Veröffentlichung kann unbelegte Universalität nicht als
freigegeben übernehmen. Fehlt benötigte Runtimeunterstützung, bleibt der konkrete
Cutover blockiert; generische B1-/B2-Fertigstellung ist kein pauschaler Vorauftrag.
Die konkrete Writer-/Reader-/Aktivierungskette steht unter V350-E3 bis V350-E6.

### V350-08 — Review und Abschluss verbindlich mit dem Produktpfad verbinden

- [ ] Im vorhandenen Review prüfen: zugesagter Scope, Zielkompatibilität des
  gesamten geänderten Abhängigkeitspfads, echte Registrierung/Bindung, native
  Belege, fortbestehende Livepolicy-Prüfung und Erhalt alter Pins. Bewusste
  autorisierte Policyänderungen über ihren vorhandenen Owner behandeln;
  die Plattformregel erzwingt keine unveränderten Allow-/Blockwerte.
  Kein neues OS-Label als
  Ersatz für die Prüfung der Methoden/Exporte akzeptieren.
- [ ] Öffentliche Recipe-/MCP-Änderungen behalten ihre bisherigen Matching-,
  Command-, Capture- und Lifecycleverträge. Keine direkten Plattform-Runner,
  neue automatische MCP-Exposition oder Tier-2-Ausweichroute schaffen.
- [ ] API/WebUI zeigt nur reale Backendzustände und den zugesagten Scope;
  unterstützte Ziele, aktuelle Voraussetzungen und tatsächliche Task-Pins
  unterscheiden. Vorhandene Facade-/DTO-Kette erweitern, falls der Produktpfad
  die Anzeige braucht; keine pauschale neue Plattformstatusoberfläche verlangen.
- [ ] Bei Installation/Upgrade nur passend qualifizierte shipped Bytes/Nachweise
  übernehmen; authored Overrides, Historie und laufende Tasks erhalten. Ein
  Plattformwechsel ersetzt keine gepinnten Artefakte; inkompatible Fortsetzung
  bleibt bis zu einem eigenen unterstützten Migrationsvertrag blockiert.
- [ ] Abschluss im normalen Paket-/PR-/Statusnachweis festhalten. Ein grüner
  lokaler Build, ein OS-Skip oder eine Plan-Checkbox reicht nicht. Bestehende
  Hooks und Freigabegates erhalten; neue Schritte sind keine zusätzlichen
  Bedienerfreigaben für jede normale Featurearbeit.
- [ ] Pro Arbeitsweg die verantwortliche bestehende Freigabestelle und den
  konkreten Nachweis benennen: Repositoryreview/Paketintegration, Zieltest-/
  Releaseabnahme beziehungsweise authored Deploymentprüfung. Review, technische
  CI-Prüfung, Komponentenapproval und aktuelle Dispatchpolicy sind verschiedene
  Gates. Ein Reviewformular ersetzt keines davon. Fehlende Enforcementstellen
  als konkrete Ownerarbeit aus V350-05/07 behandeln, nicht als bereits wirksam
  abhaken. Keine LLM-Interpretation von Plattformprosa bei Tier-0-Taskaufnahme.
  Technische Checks prüfen authentische strukturierte Angaben an ihrer
  Trustgrenze; aus untrusted Kandidaten-/Review-JSON weder erfolgreiche Tests
  noch echte native Herkunft ableiten. Fehlende Artefakte oder Fähigkeiten
  erst recht nicht durch Labels als freigegeben darstellen.

**Owner:** vorhandene Reviewer/Featureowner mit B1/B2/B3 im betroffenen Umfang.
**Abnahme:** universeller Scope nur mit belegter Vertragserfüllung; bewusst
spezifischer Scope offen benannt. Keine neue vermeidbare Plattformschuld.
V350-E1 bis V350-E8 legen die tatsächlich anzuschließenden Wege und deren
Abnahmekriterien fest; eine bloße Benennung eines Reviewers schließt sie nicht.

### V350-09 — Einführung an echter neuer Arbeit abnehmen

- [ ] Beim nächsten ohnehin beauftragten neuen Paket den vollständigen Weg
  von Scope/Reuseentscheidung über Änderung und Nachweise bis Review anwenden.
  Kein zusätzlicher Demo-Workflow und keine Pflicht, künstlich einen zweiten
  Consumer oder eine native Lücke für die Abnahme zu erzeugen.
- [ ] Die Einführungsregeln zusätzlich anhand konkreter Reviewfälle durchgehen:
  portable Pure-Logik, universelle Funktion mit fehlendem Windows-Adapter,
  ausdrücklich spezifische Shell-Aufgabe, fehlender Runner und unveränderte
  Altkomponente. Erwartete Entscheidung und zuständigen Owner dokumentieren.
- [ ] Prüfen, dass neue Arbeit nach dem Einführungspunkt die Pflichtangaben
  erhält und ein negativer Befund im bestehenden Review-/CI-/Deploymentweg
  tatsächlich die betroffene Freigabe offen hält. Kein pauschaler Erfolgsstatus
  bei ignorierten oder unzureichenden Nachweisen.
  Mindestens einen echten Paketpfad mit seinen tatsächlich ausgeführten Checks
  und Reviewentscheidungen belegen; negative Fälle können als überprüfter
  Review-/Gatevertrag behandelt werden, ohne schädliche echte Artefakte zu
  veröffentlichen. Den Entscheidungsweg für direkte Integration und installierte
  Authoringpfade ebenfalls benennen; unverbundene Pfade bleiben explizit offen.
  Bei einer neuen maschinellen Enforcementprüfung auch einen echten Ablehnungs-
  oder Sperrfall im unterstützten Draft-/Prepare-/Testpfad nachweisen, vor
  Aktivierung/Effekten und ohne Änderungen an produktiven Daten. Eine nur
  besprochene negative Entscheidung belegt keinen neu implementierten Validator.
- [ ] Einführungsabschluss in der Entwicklungspolitik und im Statusindex
  festhalten; verbleibende konkrete Infrastruktur-/Produktlücken bleiben mit
  ihrem tatsächlichen Scope offen. Keine allgemeine Windows- oder V3.51-
  Fertigstellung aus der Einführung dieser Arbeitsweise ableiten.

**Owner:** Entwicklungspolicy-/Reviewowner mit dem nächsten beauftragten Paket.
**Abnahme:** Regeln sind in den Arbeitsweg eingebunden und an echter Arbeit
angewendet; die genannten Reviewfälle liefern eindeutige Entscheidungen.
Für jeden aktuell unterstützten Erstellungs-/Integrations-/Deploymentweg sind
Owner, verbindliche Stopstelle und anwendbarer Nachweis verbunden. Ein echter
Paketpfad reicht als Anwendungsmuster, aber nicht als Beleg für technisch andere
ungeprüfte Pfade. Fehlt dort ein notwendiger Anschluss, bleibt die umfassende
Einführungsabnahme offen; bereits verbundene Pfade können ihren Teilstatus führen.

## Konkrete Festlegung der Supportmatrix

Die folgenden Unterpakete gehören zu V350-01, keine zusätzliche Architektur.
Die beschriebenen **neuen Dateien sind geplante Arbeit und existieren noch
nicht**. Alle übrigen verlinkten Quellen wurden als bestehende Anschlüsse
geprüft. Dieser Dokumentauftrag legt weder neue Dateien noch Schnittstellen an.

#### V350-01a — Eine versionierte Repositorymatrix festlegen

- [ ] Als einzige normative Repositoryquelle **neu**
  `docs/platform-support.json` mit kleinem explizitem Formatstand anlegen.
  Eine lesbare Darstellung **neu** in `docs/platform-support.md` aus denselben
  Daten ableiten; sie trägt keine abweichenden händischen Supportwerte.
  Beide Dateien über Entwicklungspolitik, vier Guides und V3.50 verlinken.
- [ ] Im Format folgende Informationen tatsächlich darstellen und strikt
  validieren: Matrixrevision/Format, stabile Zielkennung, Rust-Target-Triple,
  OS-/ABI-/Runtime-Versionsbedingungen, Prozessarchitektur, erlaubte Emulation,
  Produkt-/Komponentenprofil und Features, Benutzer-/Dienstkontext, erforderliche
  Fähigkeiten sowie Referenzen auf maßgebliche Quellen und passende Belege.
  Fehlende Werte explizit als ungeklärt modellieren; keine leeren Wildcards,
  impliziten OS-Defaults oder erfundenen unteren Versionsgrenzen zulassen.
  Zieldefinition und Profilzeile getrennt modellieren: ein Target-Triple kann
  mehrere Komponenten-/Feature-/Benutzer-/Dienstprofile haben. Zielkennung und
  Triple sind im Zielverzeichnis eindeutig; Profilkennung und die vollständige
  Kombination aus Ziel, Vertrags-/Paketidentität, Aussageebene, Features und
  Kontext sind im Profilverzeichnis
  eindeutig. Legitime Profile desselben Targets nicht als Duplikat abweisen.
  Quellen-/Belegreferenzen sind Navigationsdaten; weder ihr Vorhandensein noch
  ein selbstgesetzter Status in der Matrix authentisiert erfolgreiche Tests.
  Matrixinhalt eindeutig identifizieren: versionierte kanonische Darstellung
  oder festgelegte exakte Originalbytes mit SHA-256 im Paketnachweis und im
  späteren B1-/B2-Profilbezug. Formatversion, Profil-ID und Inhaltschecksumme
  sind unterschiedliche Angaben. Gleiche ID mit veränderten Bytes darf keine
  alte Prüfung erben. JSON auf jeder Ebene auf doppelte/unbekannte Schlüssel,
  falsche Typen, unzulässiges null, nichtendliche Zahlen und unaufgelöste
  Referenzen prüfen; numerische Versionsstrings nicht still konvertieren.
- [ ] Entwicklungs-Sollziele von belegten Supportaussagen trennen. Die folgenden
  vier Zielkennungen sind hier nur die verbindlichen geplanten Target-Triple,
  keine bereits freigegebenen Produktzeilen:

  | Verbindliches Ziel | Zu klärende native Grenzen |
  | --- | --- |
  | `x86_64-unknown-linux-gnu` | Distribution/OSbereich, glibc und weitere benötigte Laufzeitbibliotheken, tatsächlicher Kernel-/Sandboxpfad, Desktop- oder Headless-Secretstore. |
  | `aarch64-apple-darwin` | Mindest-macOS und Mach-O-Deploymentziel aller geladenen Bestandteile; ARM64 nativ, Desktop-/Dienstkontext und Keychain. |
  | `x86_64-apple-darwin` | Eigenes Intel-Binär-/Runtime-/Testprofil; ARM64-/Rosetta-Belege nicht ohne gesonderten Kompatibilitätsnachweis übernehmen. |
  | `x86_64-pc-windows-msvc` | Unterstützte Windowsversionen, MSVC-/CRT-Anforderungen, DLL-/Workerauflösung, nativer Prozess-/Sandboxpfad und Secretstorekontext. |

- [ ] Zielprofile für portable Komponente, vollständigen Workflow und Produkt
  unterscheiden. Die Gesamtproduktzeile darf bei bestehenden Windowslücken offen
  bleiben, während eine unabhängige Pure-Komponente auf allen vier Zielen
  abgenommen wird. Ein neuer vollständiger Workflow benötigt dagegen sämtliche
  von ihm tatsächlich verwendeten Runtime-/Datenbank-/Adaptervoraussetzungen.
- [ ] Repositorymatrix ist eine Entwicklungs-/Releasepolicy, kein zweiter
  Runtimekatalog und keine Toolpermission. Taskaufnahme liest kein Markdown/JSON
  aus dem Checkout. Für Runtimegeltung dient ausschließlich der bestehende
  B1-/B2-Vertrag gemäß E3/E4, mit exakten Herkunfts-/Versionsreferenzen.

**Owner:** Entwicklungspolicyowner koordiniert; B1 benennt Nachweisbedeutung,
B2 Profil-/Auswahlreferenzen, B3 native Grenzen. **Abnahme:** strikt lesbarer
Formatentwurf mit vier Sollzeilen und eindeutiger Aussageebene; unbekannte
Produktgrenzen ergeben keine Supportfreigabe. Doppelte IDs/Triples, unbekannte
Formatversionen und widersprüchliche Architektur-/ABIangaben werden im jeweiligen
Verzeichnis abgewiesen; zwei unterschiedliche zulässige Profile eines Targets
werden akzeptiert. Unaufgelöste Profilreferenzen und widersprüchliche doppelte
Profilkombinationen scheitern. Die Sollzielmenge darf ein Autor nicht durch
Löschen einer Profilzeile still verkleinern.

#### V350-01b — Versionsgrenzen aus dem konkreten Abhängigkeitspfad ableiten

- [ ] Mit [Cargo.toml](Cargo.toml), [Cargo.lock](Cargo.lock), den betroffenen
  Cratemanifesten und [package-feature-flags.sh](scripts/ci/package-feature-flags.sh)
  das genaue Paket-/Featureprofil bestimmen. Rust-MSRV beziehungsweise
  Compilerstand von minimaler OS-/CRT-Version unterscheiden. Das vorhandene
  Composition-CI-Profil ist ein Ausgangspunkt, keine allgemeine Produktkonfiguration.
  Zur Aussage gehören nur die tatsächlich benötigten Laufzeitabhängigkeiten
  des benannten Profils. Die native Testharness-/Buildumgebung separat erfassen;
  deren zusätzliche Abhängigkeiten dürfen eine unabhängige Pure-Komponente
  nicht pauschal zum vollständigen Produkt erklären. Ein echter konsumierender
  Workflow benötigt weiterhin seinen kompletten Laufzeitpfad.
- [ ] Native Voraussetzungen aus [Embedded-PG-build.rs](crates/brassclaw_embedded_postgres/build.rs),
  [Checksummen](crates/brassclaw_embedded_postgres/src/checksums.rs),
  [Keychainadapter](crates/brassclaw_secrets/src/keychain.rs),
  [Workerauflösung](crates/brassclaw_monty_host/src/process.rs),
  [.cargo/config.toml](.cargo/config.toml) und den tatsächlichen geladenen
  Artefakten erfassen. Ein bekannter PostgreSQL-Downloadtarget beweist kein
  funktionierendes pgvector-/Produktpaket.
- [ ] Auf der jeweiligen nativen Prüfplattform Binärheader, dynamische
  Abhängigkeiten und tatsächliche Laufzeit prüfen: Linux ELF-/Symbolversionen,
  macOS Deployment-/Load-Commands und Windows PE-/Import-/CRT-Anforderungen.
  Vor Implementierung geeignete offizielle Werkzeug-/OS-Dokumentation für die
  gewählten Mindestversionen heranziehen; Prüfkommandos und tatsächliche Outputs
  im vorhandenen Build-/Paketbeleg erhalten. Keine Targetprogramme auf dem
  fremden Buildhost ausführen.
- [ ] Für jede Kompatibilitätsdimension alle Anforderungen des ausgewählten
  transitiven Pfads zusammenführen: strengste untere Grenze, zusätzliche obere
  Ausschlüsse und Fähigkeiten erhalten. Unvereinbare Anforderungen ergeben
  ein blockiertes Profil, keinen geratenen Durchschnitt oder neuesten Runner
  als stillen Mindestwert. EOL-/Supportzusage ausdrücklich festlegen.
  Versionen je Plattform mit expliziter Vergleichsregel behandeln, nicht als
  lexikografisch sortierte Strings oder ein einheitliches Semver für alle OS.
  Disjunkte unterstützte Bereiche, API-/CPU-Anforderungen und Ausnahmen erhalten;
  eine einfache Zahl als globale höchste Mindestversion ist dafür ungeeignet.
- [ ] Datierten Bestandsbefund und aktuelle Prüfbasis trennen: der vorhandene
  [Modal-Buildvertrag](docs/modal-cross-build.md) nennt für seinen Apple-ARM64-
  Pfad macOS 14.0; das ist zunächst zu verifizierende Eingabe, kein pauschaler
  Wert für jeden Intel-/Featurepfad. Runnernamen aus dem
  [Releaseworkflow](.github/workflows/release.yml) sind Testumgebungen, keine
  Mindest-OS-Versionen.

**Abnahme:** jede veröffentlichbare Profilzeile hat hergeleitete Grenzen mit
Source-/Artefaktbezug und Testumgebung. Ein erforderlicher unbekannter Wert
blockiert diese Aussage; ungeklärte fremde Produktprofile blockieren keine
technisch unabhängige Komponentenaussage. Quellenrecherche, Paketinspektion und
native Ausführung werden im Beleg getrennt ausgewiesen.

#### V350-01c — Nachweismatrix und Regression bei Matrixänderungen definieren

- [ ] Pro Profil verbindlich festlegen, welche bestehende Testsuite/Testfälle
  fachliche Logik, native Adapter, Bindings/ordinary Ausführung und gegebenenfalls
  Installation/Upgrade/Shutdown belegen. Tatsächliche Cargo-Manifeste, Features,
  Casefilter und Voraussetzungen in den vorhandenen Testplänen benennen;
  kein alleiniger Verweis auf „Tests grün“ oder `cargo check`.
  Das erste Inventar beginnt an folgenden tatsächlichen Dateien; deren heutige
  Plattformabdeckung nicht voraussetzen:

  | Vertragsbereich | Vorhandene Test-/Quellenbasis | Erforderlicher Anschluss |
  | --- | --- | --- |
  | Rekursive Pure-/Eingabeverträge | [value_contract.rs](crates/brassclaw_skills/src/value_contract.rs) | Passende vorhandene Unitcases im Skills-Paket auswählen; fachlich neue Pure-Logik zusätzlich an ihren eigenen Exporten prüfen. |
  | Lokale Dateieffekte/Containment | [local.rs](crates/brassclaw_filesystem/src/local.rs) | Native vorhandene Cases und tatsächlich neu benötigte Windows-/Filesystemnegativfälle; Unsupported nicht als erfüllte Capability zählen. |
  | Montyprozess/Childsteuerung | [monty_control-Manifest](tests/monty_control/Cargo.toml), [Monty-Hostprozess](crates/brassclaw_monty_host/src/process.rs) | Tatsächliche Host-/Child-/Cancelcases auf passendem OS; separate Testworkspace beachten. |
  | Review-/Katalog-/ordinary Produktpfad | [Reviewtests](crates/brassclaw_reborn_composition/src/pg_review_submission_tests.rs), [Deploymenttests](crates/brassclaw_reborn_composition/src/runtime/tests/component_deployment_tests.rs) | Konkrete eingebundene Compositioncases mit echtem PG/Skills-DB-Pfad wählen; der Dateiname allein bestimmt keinen gültigen Cargo-Filter. |
  | Keychain, Embedded PG, Paket-/Installationspfad | [Keychainquelle](crates/brassclaw_secrets/src/keychain.rs), [Embedded-PG](crates/brassclaw_embedded_postgres/src/lib.rs), [Installertests](scripts/test_installer.py) | Isolierte native Cases und zum neuen Produktumfang passende Paketprüfung ergänzen; generische Env-/Mock-/Unix-Installertests zertifizieren keinen nativen Windowsbackend. |

  Vor Festlegung jedes Casefilters die tatsächlich eingebundenen Tests/Features
  des jeweiligen Manifests bestimmen und ausgewählte Cases nachweisen. Neue
  Negativfälle in der vorhandenen besitzenden Testsuite ergänzen. Testlisten und
  Ausführung unter den geltenden Screen-/Quellen-/Ressourcenregeln durchführen.
- [ ] Für eine Versionsspanne native Laufzeitbelege an der unteren zugesagten
  Grenze und einer aktuellen geeigneten Umgebung vorsehen. Einzelne höhere
  Runner belegen keine ältere Mindestversion. Bei zulässiger Belegübertragung
  Quelle, unveränderte relevante Bytes und konkrete Kompatibilitätsbegründung
  angeben; erforderliche Betriebssystem-/ABI-Belege nicht dadurch ersetzen.
  Bei disjunkten Bereichen jede zugesagte untere Grenze und bekannte relevante
  Bruchstellen berücksichtigen. Zwei bestandene Endpunktläufe allein beweisen
  nicht sämtliche Zwischenversionen; die Bereichszusage benötigt zusätzlich
  begründete API-/ABI-Kompatibilität und bekannte Ausschlüsse im Profil.
- [ ] Änderungen an Zielumfang oder Mindestversionen als Vertragsänderung
  behandeln: betroffene Consumer/alte Supportclaims prüfen, bestehende Belege
  nicht umdeuten und retained Task-Pins erhalten. Eine Matrixänderung zieht nur
  tatsächlich betroffene Checks nach sich; keine automatische Neuqualifikation
  aller installierten Komponenten.

**Abnahme:** jeder neue Pakettyp kann seine benötigten Zellen und Belege eindeutig
bestimmen; Matrixverengung oder Versionserhöhung wird nicht als normale grüne
Wartung durchgeschleust. Fehlende untere Grenzbelege sind explizit offen.

#### V350-01d — Kleinen technischen Repositorycheck anschließen

- [ ] **Neu geplant:** `scripts/ci/check-platform-support.py` und fokussierte
  Tests `scripts/ci/test_platform_support.py` zur strikten Prüfung der neuen
  Repositorymatrix und ihrer CI-Zuordnung. Auf Standardbibliothek/den vorhandenen
  CI-Einstieg setzen, kein Testservice, keine Runtime-Policyengine.
- [ ] Der Checker prüft Schema, Pfade, eindeutige Ziele, Profilreferenzen und
  erwartete Gates; er interpretiert keine Fachprosa und bestätigt keine Q1/Q2
  oder native Tests. Tatsächliche Jobausführung wird in E2/E7 anhand der CI-
  Ergebnisse und exakten Belege geprüft, nicht durch ein selbstgesetztes
  `passed` in dieser JSON-Datei.
  Den erzeugten Markdownstand deterministisch prüfen; geänderte Matrix ohne
  passende lesbare Darstellung oder manuell abweichende Supportwerte scheitern.
  Geprüfte Basismatrix und Kandidatenrevision vergleichen: gelöschte Pflichtziele,
  umbenannte Profile mit geringerem Umfang und erhöhte Mindestversionen müssen
  im bestehenden Review als ausdrückliche Vertragsänderung sichtbar sein.
  Der Checker authentisiert diese Scopeentscheidung nicht selbst.
  Vor dem ersten Matrixstand die vier beschlossenen Sollziele gegen den
  Einführungsscope prüfen; danach die tatsächliche freigegebene Basismatrix
  verwenden. Ohne bekannte Basis nicht einfach die Kandidatenmatrix als eigene
  Vergleichsgrundlage akzeptieren. Für einen bewusst vollständigen neuen
  Anfangsstand ist eine ausdrückliche überprüfte Scopeentscheidung erforderlich.
- [ ] Strukturelle Matrixdaten und die vom echten Workflow gelieferten
  Job-/Caseergebnisse als getrennte Eingaben behandeln. Resultate an Commit,
  Matrixinhalt/Revision, Profil, Target und verwendeten Workflowstand binden.
  Keine GitHub-YAML-Semantik durch fragile Regex-Prüfung als vollständig
  verifiziert ausgeben. Statische erwartete Jobreferenzen mit dem tatsächlichen
  Workflowanschluss abgleichen; die dynamischen Resultate liefert dessen
  bestehender Sammeljob. Fehlt eine benötigte Ergebnisquelle, ist das offen.
  Benötigte Quellen-/Belegdateien und generierte Darstellung relativ zum
  Repository auflösen; absolute Maschinenpfade, Symlinkescape und fremde
  Ersatzdateien nicht als vorhandene interne Referenz zählen. Geheimnisse,
  personenbezogene Inhalte und Hostpfade gehören nicht in die öffentliche Matrix.
- [ ] Daten- und Checkeränderungen in vorhandene Changefilter aufnehmen, damit
  `docs/`- oder `.md`-Fastpaths sie nicht fälschlich als reine Prosa behandeln.

**Abnahme:** ungültige Matrix, fehlendes erforderliches Gate und unbekanntes
Profil scheitern technisch. Unveränderte unabhängige Prosadokumente behalten
den bestehenden schnellen Dokumentationspfad. Die neuen Dateien sind erst nach
ihrer tatsächlichen Implementierung als vorhanden zu verlinken.

## Konkrete Anschlüsse der Enforcementpfade

E1 bis E8 konkretisieren V350-02/06/07/08/09. Sie begründen keine neue globale
Approvalinstanz. „Blockieren“ heißt am angegebenen vorhandenen Gate vor Effekt/
Publikation ablehnen oder die konkrete Zielabnahme offen halten; es ist keine
zusätzliche manuelle Toolfreigabe. B1 besitzt semantische Qualifikation, B2 die
kohärente Auswahl, B3 technische Fakten und den Laufzeitbetrieb.

#### V350-E1 — Repositoryreview und direkte Integration

- [ ] [Entwicklungspolitik](docs/development-policy.md), [AGENTS.md](AGENTS.md),
  [PR-Vorlage](.github/pull_request_template.md) und die beiden vorhandenen
  Reborn-Entwicklungsanleitungen verbinden. Matrixrevision und betroffene Profile
  im schon vorgesehenen Paketnachweis angeben, nicht einen weiteren Bericht pro
  Commit einführen. Instanz-Authoring verwendet E3/E4, kein Git-PR als Ersatz.
  Bei Änderungen an Matrix, Checker oder Workflow die bisherige Verpflichtung
  und den vorgeschlagenen Nachfolger gemeinsam reviewen. Ein Autor darf seine
  eigene Änderung nicht durch gleichzeitig entfernte Pflichtziele selbst
  zertifizieren. Der Review bleibt ein vorhandener Verantwortungsweg, kein
  neues Runtime-Grant oder zusätzlicher menschlicher Seedapprover.
- [ ] Für PRs/merge queue gelten die bestehenden Review- und CI-Gates. Für
  direkte Integration muss der führende Integrationsowner dieselben notwendigen
  Nachweise vor Integration prüfen. Nach einem Main-Push prüft CI den exakten
  veröffentlichten Stand erneut im betroffenen Umfang; nachträgliche CI allein
  verhindert keinen bereits erfolgten Push und wird nicht so bezeichnet.
- [ ] Technischen Branchschutz/Required Checks nicht als vorhanden voraussetzen
  oder ohne gesonderte Autorisierung umkonfigurieren. Wo es keinen technisch
  geschützten Gitpfad gibt, bleibt die Kontrolle ein verbindliches Reviewgate;
  dieser Umfang wird im Einführungsstatus ausdrücklich benannt.

**Abnahme:** PR und direkter Integrationsfall haben denselben Plattformscope
und erforderliche Belege. Ein allein ausgefülltes Template, fehlendes Windows-
Ergebnis oder eine Quelle nach dem geprüften Stand ermöglicht keine Zielabnahme.

#### V350-E2 — Changefilter, native Jobs und abschließender CI-Status

- [ ] In [classify-test-scope.sh](scripts/ci/classify-test-scope.sh), dessen
  [Tests](scripts/ci/test-classify-test-scope.sh) und der bestehenden
  [Embedded-Input-Erfassung](scripts/ci/embedded-input-paths.py) die betroffenen
  Matrix-/Checker-/Seed-/Adapterpfade korrekt klassifizieren. Aktuelle Ausgaben
  wie `docs_only` und `has_reborn_tests` sind vorhandene Scopeflags, noch keine
  vollständige Plattformklassifikation. Eine erforderliche Ergänzung explizit
  von Produzent bis Consumer durchziehen, nicht bloß in YAML referenzieren.
- [ ] Im [Reborn-Testworkflow](.github/workflows/reborn-tests.yml) die Jobs
  `changes`, `package-matrix`, `matrix-config`, `crate-tests`, `windows-build`
  und den abschließenden `reborn-tests` gemeinsam prüfen/erweitern. Der derzeitige
  `windows-build` führt `cargo check` aus und hängt von `full_validation` ab;
  das ist kein nativer Funktionstest. Benötigte native Zielcases über bestehende
  Jobstruktur ausführen, nötigenfalls gezielt neue Jobs in demselben Workflow.
- [ ] Für PR, merge_group, Main-Push, workflow_dispatch und workflow_call muss
  derselbe betroffene Vertrag mindestens denselben erforderlichen Zielumfang
  abdecken. Zusätzliche vollständige Prüfungen sind zulässig, sofern begründet;
  die Ereignisse haben nicht notwendigerweise identische Vergleichsbasen oder
  getestete Commits. Tatsächlichen Source-SHA und Vergleichsbasis je Lauf erfassen;
  bei fehlender belastbarer Diffbasis konservativ vollständigen nötigen Umfang
  wählen. Ein ungetesteter Mergecommit erbt nicht allein aufgrund eines grünen
  PR-Headlaufs dessen Status. Explizite
  abgespeckte Läufe dürfen Beobachtungsbelege liefern, aber keine vollständige
  Zielabnahme vortäuschen. Der `if: always()`-Sammeljob muss alle erforderlichen
  Zieljobs auf tatsächlichen Erfolg prüfen, einschließlich gezielter Cases > 0.
  Failure, Cancel, Timeout, fehlender Output und unzulässiger Skip blockieren;
  echte Nichtbetroffenheit benötigt den vorher bestimmten Scopeentscheid.
  Bei aus früheren Läufen wiederverwendeten Resultaten zusätzlich Workflow-
  Identität/Herkunft und unveränderte relevante Test-/Gateimplementierung prüfen.
  Ein beliebiges erfolgreiches Checklabel, ein vom Kandidaten hochgeladenes
  JSON oder ein fremder Forklauf ersetzt keine vertrauenswürdige Ausführung.
- [ ] [Code-Style](.github/workflows/code_style.yml) weiterhin für Format/Lint/
  Boundarychecks nutzen; `clippy-windows` ist kein Ersatz für native Verhaltenstests.
  Build-/Target-/Cargo-Featureprofile aus bestehenden Skripten übernehmen;
  native Testarchitektur und verwendetes Target tatsächlich protokollieren.
  Runner-/Image-/Toolchainupdates können relevante native Voraussetzungen
  ändern. Tatsächliche Versionen mit den Belegen erfassen, nicht nur bewegliche
  Labels wie `*-latest`; nach relevanter Drift die betroffenen Claims prüfen,
  keine automatische Vollwiederholung unveränderter unabhängiger Nachweise.
  Bei Runnerausfall darf ein vorhandener qualifizierter gleichwertiger Runner
  derselben Ziel-/ABI-/Kontextgrenzen übernehmen. Fehlt er, bleibt diese Zelle
  offen; kein Downgrade auf Crossbau, Mock oder grüne Ausnahme.
  Flaky-/Timeoutfälle untersuchen und im selben Case reparieren, statt den
  Pflichtcase zu entfernen oder bis zu zufälligem Erfolg zu wiederholen.

**Abnahme:** fokussierte Klassifikatortests für Matrixdatei, Checker, native
Adapter, eingebettete Anleitung und reine Prosa; echte benötigte Zielcases;
Negativfälle für fehlenden/geskippten Job und null ausgewählte Tests. Veränderte
Roll-up-Logik muss diese Ergebnisse tatsächlich ablehnen. Nicht alle vorhandenen
Heavy-/Replayjobs pauschal für jede portable Bibliotheksänderung erzwingen.

#### V350-E3 — Reviewaufnahme, generierte Komponenten und Draftpersistenz

- [ ] Vorhandene Route in [router.rs](crates/brassclaw_webui_v2/src/router.rs)
  und `handlers::submit_component_review` in
  [handlers.rs](crates/brassclaw_webui_v2/src/handlers.rs) über
  `RebornServicesApi::submit_component_review`/
  `RebornServices` in [reborn_services.rs](crates/brassclaw_product_workflow/src/reborn_services.rs)
  zu `RecipeStore::submit_component_review` in
  [recipes.rs](crates/brassclaw_product_workflow/src/recipes.rs) und dessen
  `PgRecipeStoreFacade`-Implementierung in
  [pg_recipe_store.rs](crates/brassclaw_reborn_composition/src/pg_recipe_store.rs)
  durchgängig anschließen. Keine Plattformsemantik ausschließlich im HTTP-Handler
  prüfen, sonst umgehen interne/agentische Aufrufer sie.
- [ ] Tatsächliche Reviewaufnahme ist unter anderem
  `pg_review_submission::submit_with_catalogue_prepared` in
  [pg_review_submission.rs](crates/brassclaw_reborn_composition/src/pg_review_submission.rs).
  Den vorhandenen Kompatibilitätszweig `submit` ebenfalls inventarisieren;
  fehlender Katalog darf keine Plattformapproval erzeugen. B1-Subject/eigene
  Funktion und echte Beobachtung um benötigte Geltungsbezüge erweitern.
- [ ] Weitere Writepfade ausdrücklich erfassen:
  [pg_python_code_store.rs](crates/brassclaw_reborn_composition/src/pg_python_code_store.rs)
  mit `create_and_submit_review` und `create_and_submit`,
  [pg_skill_store.rs](crates/brassclaw_reborn_composition/src/pg_skill_store.rs)
  mit `insert` sowie `PgComponentRevisionStore::stage`/
  `retain_packaged_draft` in [revision_store.rs](crates/brassclaw_skills/src/revision_store.rs).
  Ihre realen produktiven Caller und Featuregates aufzeichnen. Diese Methoden
  sind Speicher-/Reviewmechanik, keine eigenständige Aktivierungsberechtigung.
- [ ] Zulässige unvollständige Drafts weiter speichern können; fehlende
  Plattformbelege bleiben sichtbar und verhindern die spätere betroffene Freigabe.
  Generierte Definitionen durchlaufen denselben B1-/B2-Pfad. Rohe Inserts,
  `source`-/Statuslabels oder Kandidaten-JSON erzeugen keinen vertrauenswürdigen
  Nachweis. Keine unnötige weitere Human-Q2 zusätzlich zum authored Vertrag.
- [ ] Aufnahme eines Drafts von vertrauenswürdigem Approvalwrite trennen:
  vorhandene `pg_association_review::prepare`/`approve` in
  [pg_association_review.rs](crates/brassclaw_reborn_composition/src/pg_association_review.rs)
  und `prepare_human_association_review`/`record_human_association_approval` in
  [association_review_store.rs](crates/brassclaw_skills/src/association_review_store.rs)
  behalten die tatsächliche Subject-/Checksum-/Q2-Grenze. Für Pure Subjects
  den test-only Helfer `record_pure_component_approval` und den nativen Writer
  `record_qualified_shipped_approval` in
  [pg_pure_component_approval.rs](crates/brassclaw_reborn_composition/src/pg_pure_component_approval.rs)
  sowie ihre tatsächlichen zulässigen Producer/Leser im B1-Owner erweitern.
  **Istgrenze:** `record_pure_component_approval` steht unter `#[cfg(test)]`
  und ist kein installierter authored Approvalwriter. Der shipped Writer
  verlangt `NativeApprovalPublication`; er nimmt keine beliebige öffentliche
  Erfolgsdeklaration an. Einen fehlenden authored Producer im bestehenden B1-
  Paket tatsächlich implementieren, nicht den Testhelfer freischalten oder
  shipped Herkunft für authored Inhalte behaupten.
  Ihre heutigen unterstützten Profile nicht als allgemeinen fertigen
  Plattformapprovalvertrag ausgeben; vorhandene offene Own-A-/S-Cutovergrenzen
  bleiben bindend. Gewöhnlicher Modell-/Recipeinput erhält keine Q2-Writeauthority.

**Abnahme:** echte HTTP- und interne Aufrufe erreichen denselben Subject-/
Freigabeowner; ein universeller Draft mit erforderlichem, fehlendem Windowsbeleg
bleibt ohne Freigabe. Ein ausdrücklich zulässiger spezifischer Draft benötigt
nur seinen tatsächlich beauftragten Zielumfang. Manipulierte Herkunft
oder ein Statusupdate lässt ihn nicht in den freigegebenen Katalog gelangen.
Vorhandene [Reviewtests](crates/brassclaw_reborn_composition/src/pg_review_submission_tests.rs)
und [Source-Reviewfälle](crates/brassclaw_reborn_composition/src/runtime/tests/qualified_source_review_tests.rs)
gezielt ergänzen; echte PG-/Reviewpfade statt duplizierter Prüfimplementierung.

#### V350-E4 — Read-only Deploymentvorbereitung und atomare Aktivierung

- [ ] `prepare_component_deployment` und `activate_catalogue` über dieselbe
  Handler-/Facade-/`RecipeStore`-Kette wie E3 verbinden; die vorhandenen Requests
  heißen `PrepareComponentDeploymentRequest` und `ActivateCatalogueRequest`,
  das Vorbereitungsergebnis `ComponentDeploymentPlan` in `recipes.rs`.
  Ihre heutigen Strukturen enthalten dadurch noch keine neue Plattformprüfung.
- [ ] B2-Prüfung an `component_deployment::prepare_with_preparation` und
  `verify_publication` in [component_deployment.rs](crates/brassclaw_reborn_composition/src/component_deployment.rs)
  sowie `InstalledMontyCatalogue::prepare_authored_original`/
  `activate_authored_prepared` und dem serialisierten Veröffentlichungspfad in
  [authored_monty_catalogue.rs](crates/brassclaw_reborn_composition/src/authored_monty_catalogue.rs)
  anschließen. Read-only Preview muss vor Effekten fehlen/inkompatibel benennen;
  Aktivierung muss die notwendige Prüfung im vorhandenen CAS-/Transaktionspfad
  erneut durchführen. Vorschau oder Callerbestätigung ist keine Freigabe.
  **Istgrenze:** `prepare_original` ruft vor seiner Read-only-DB-Transaktion
  `reconcile_committed_runtime_locked` aus
  [catalogue_publication.rs](crates/brassclaw_reborn_composition/src/catalogue_publication.rs)
  auf. Das kann eine bereits committete Generation in Runtime/Discovery nachziehen.
  Die gesamte heutige Anfrage ist deshalb nicht allein wegen `read_only(true)`
  als vollständig zustandslos belegt. Vorhandene Reconciliation eines bereits
  publizierten Zustands von Prüfung/Aktivierung des neuen Kandidaten trennen und
  separat testen. Falls die zugesagte Preview-API darüber hinaus vollständige
  Zustandsfreiheit verlangt, den Vorabpfad im selben Owner entsprechend ändern.
- [ ] Vor neuen Format-/DTO-Feldern den konkreten B1/B2-Entwurf abschließen:
  exaktes Reviewsubject samt Funktion/Assoziation, Sollmatrixrevision/-profil,
  technischer Ziel-/ABI-Vertrag, ausgewählte native Artefaktidentität/Checksumme,
  geprüfte B1-Nachweisreferenzen und Herkunft. Bestehende Referenztypen nutzen;
  keine Beispiel-JSON-Schlüssel als bereits unterstützte API behandeln.
  Benötigte DB-Migration und alle strikten Parser/Hashes aus dem
  [B2-Inventar](docs/reborn/bob2-retained-reader-inventory.md) gemeinsam ändern.
- [ ] Keine Prüfung nur unter optional vorhandenen `deployment_subjects`
  verstecken: `verify_publication` besitzt derzeit einen leeren-Subject-Zweig.
  Auch Aktivierung ohne explizite Deploymentpins muss im zentralen Katalogowner
  die erforderlichen approvals/target-/Artefaktbedingungen erfüllen. Legacy-
  Semantik bleibt erhalten, ist aber keine neue universelle Bescheinigung.
  Prüfung und Veröffentlichung müssen dieselbe immutable Matrix-/Profil-
  Inhaltsreferenz sowie dieselbe freigegebene Graph-/Artefaktauswahl verwenden.
  Ändert ein konkurrierender Writer diese Basis, im vorhandenen CAS-Konfliktpfad
  ablehnen beziehungsweise read-only neu vorbereiten; keine zweite laufende
  Auswahl unter dem alten Prüfstatus einschieben. Ein verlorenes Commit-ACK
  wird über die ursprüngliche Aktivierungsidentität gelesen/reconciled,
  nicht durch eine neue Aktivierungs-ID oder blindes erneutes Schreiben ersetzt.
- [ ] Formatcutover als vorhandenes Owner-Rollout durchführen: zuerst die
  benötigten neuen Leser mit unveränderter alter Bedeutung anschließen und
  prüfen, dann neue Writer/Emission aktivieren. Noch nicht lesbare Profile
  nicht zwischenzeitlich veröffentlichen. Neue Dokumentation/Formate allein
  schalten keine Consumer frei. Die vorhandenen DB-/Kataloggenerationen und
  effective Zustände müssen tatsächliche Aufnahme beziehungsweise Fehler zeigen.
  Neu angelegte Inhalte dürfen nicht mittels selbstgewähltem altem Datum,
  Format-/`source`-Label oder kopierter Approvalreferenz als ausgenommener
  Altbestand gelten; geprüfte Originalidentität und bestehende Herkunft prüfen.
- [ ] Vor Publikation den zulässigen Rückweg festhalten: alte Binärversionen
  können neue Profile/Migrationen möglicherweise nicht lesen. Inkompatiblen
  Rollback ausdrücklich blockieren oder einen bereits unterstützten geprüften
  Rückweg über den vorhandenen Upgrade-/Katalogowner verwenden. Keine angewandte
  Migration umschreiben, kein automatisches Downgrade und kein Löschen benötigter
  historischer Artefakte. Ein ausdrücklich autorisierter Wechsel für neue Arbeit
  ändert weder alte Task-Pins noch deren offene Effektzustände.

**Abnahme:** Preview aktiviert weder den angefragten Kandidaten noch dessen
Tooleffekte/Qualifikationsworkflow; gegebenenfalls notwendige bestehende
Reconciliation ist separat ausgewiesen. Eine gültige direkte Aktivierung ohne
Preview/optionale Pins bleibt zulässig, wenn alle zentralen Prüfungen erfolgreich
sind. Eine unzulässige Auswahl muss auch auf diesem Weg scheitern. Manipulierte Referenz,
falsche ABI, fehlendes Artefakt, veraltete Generation und Änderung zwischen
Prepare/Activate scheitern vor Publikation. Unveränderte zulässige Altgraphen/
Pins behalten ihren bisherigen Scope. Die vorhandenen
[Deploymenttests](crates/brassclaw_reborn_composition/src/runtime/tests/component_deployment_tests.rs)
und betroffenen Authoring-/Katalogtests mit echtem PG und gewöhnlicher Runtime
erweitern; kein zweiter Aktivierungsdienst.

#### V350-E5 — Retained Aufnahme, Child, Resume und MCP

- [ ] Im vorhandenen [installed_monty_catalogue.rs](crates/brassclaw_reborn_composition/src/installed_monty_catalogue.rs)
  `verify_source_selection` und `verify_retained_selection` sowie
  `verify_selected_approvals` in `authored_monty_catalogue.rs` konsumieren nur
  tatsächlich angeschlossene B1-/B2-Verträge. Die technische Profilprüfung
  erfolgt an vertrauenswürdigen Hostfakten, nicht über `PlatformInfo`-Prompttext.
- [ ] Reale Consumer aus [monty_child_tasks.rs](crates/brassclaw_reborn_composition/src/monty_child_tasks.rs),
  [mcp_recipe_catalogue.rs](crates/brassclaw_reborn_composition/src/mcp_recipe_catalogue.rs),
  [mcp_chat_bridge.rs](crates/brassclaw_reborn_composition/src/mcp_chat_bridge.rs)
  und dem B2-Inventar mit den konkret unterstützten ordinary/private/Prefix-/
  Wait-/Resumepfaden abgleichen. Keine Profile veröffentlichen, bevor alle
  betroffenen Leser den neuen Vertrag verstehen.
- [ ] Aktuelle technische Capability-/Policyprüfung über den vorhandenen
  [Monty-Kerneladapter](crates/brassclaw_reborn_composition/src/monty_kernel.rs)
  und dessen tatsächliche Dispatchowner erhalten. Zielverfügbarkeit grants
  nichts. Neue Tasks pinnen passende Artefakte; alte Tasks behalten ihre Bytes,
  beim inkompatiblen Hostwechsel blockieren. MCP bleibt qualifizierter Command
  über gewöhnlichen Chat, ohne direkten nativen Plattformrunner.
  Den historischen Ziel-/Profilvertrag samt ursprünglichem Matrixbezug in der
  retained Auswahl erhalten. Eine geänderte Repositorymatrix aktualisiert
  weder alte Approvals noch Task-Pins. Beim Resume prüfen: ursprünglicher
  gültiger Vertrag, originale Artefakte und aktuelle technische Verfügbarkeit/
  Kernelpolicy; nicht pauschal die neueste Matrix auf alte Tasks anwenden.
  Das erhält nur tatsächlich gültige Originale, keine korrupte oder nie
  freigegebene Altselektion. Im MCP-Pfad bleibt der vor Capture angekündigte
  Commandvertrag von der späteren Taskauswahl getrennt.
  Gepinnte Matrix-/Profilbytes, Approvalreferenzen und native Artefakte so lange
  behalten, wie Tasks/Waits/unterstützte Wiederaufnahme sie benötigen. Cache-
  Eviction ist keine Erlaubnis, neue Artefakte unter derselben Identität zu bauen.
  Fehlende Bytes aus der vorhandenen vertrauenswürdigen Retention mit geprüftem
  Originalchecksum wiederherstellen oder Fortsetzung blockieren; keine neue
  Artifactregistry und kein stiller Fallback. Cancel/Stalegeneration bleibt
  beim Warten auf technische Verfügbarkeit wirksam.

**Abnahme:** neuer Task wählt die qualifizierte Zielimplementierung; Child/
Wait/Resume behalten Originalpins. Wegfall einer Fähigkeit oder Liveblock vor
Dispatch scheitert regulär, ohne No-Match-Fallback oder Artefaktersatz. Geänderter
MCP-Command vor Capture wird abgewiesen, nach Capture bleibt normale Taskretention.

#### V350-E6 — Auslieferung kanonischer Definitionen und Installation

- [ ] Neue/angepasste shipped Definitionen durch vorhandene Konstruktoren und
  B1-Qualifikationsowner aufnehmen. Als reale Quellen die
  [Skillseeds](crates/brassclaw_skills/src/builtin_bootstrap.rs),
  [globalen Komponenten](crates/brassclaw_skills/src/global_bootstrap_components.rs),
  [Composition-Seedquellen](crates/brassclaw_reborn_composition/src/builtin_bootstrap.rs)
  und deren tatsächliche Aufrufer inventarisieren; keine komplette Seedmigration.
- [ ] Vor Auslieferung passende native Belege/Revisionen erzeugen, im vorhandenen
  immutable Paket-/Installationowner mit Herkunft übertragen. Der Einstieg
  `InstalledMontyCatalogue::boot` in `installed_monty_catalogue.rs` ist der
  reale Startupanschluss. Dort als Sollverhalten sicherstellen, dass nur genau
  qualifizierte kanonische Definitionen im belegten Geltungsbereich aufgenommen
  werden; die Existenz der Methode belegt keinen bereits vollständigen Transfer.
  Die aktuelle Implementierungsreife dieses Transfers im Statusindex prüfen;
  fehlende Unterstützung bleibt Ownerarbeit, keine Bitte um installierte Q2.
- [ ] Neues profiliertes Paket technisch prüfen: Bytes/Checksummen, Schema/
  Migration, Persistenz, Laden/Binding und aktuelle Kernelpolicy. Startup führt
  keine Komponenten-Q1-/Behaviorfixtures aus. Authored Overrides und alte Pins
  bewahren; Umzug schafft keine universelle Artefaktsubstitution.

**Abnahme:** erste Installation, wiederholter Start und Upgrade übernehmen die
exakten shipped Nachweise ohne Qualifikationsadmission; falsches Ziel-/
Artefaktpaket scheitert technisch, ohne erfundene positive Quittung. Nur für
den konkreten neuen Verbraucher nötige Paketlücken schließen.

#### V350-E7 — Release-/Tagpfad gegen bloßen Build-Erfolg absichern

- [ ] [release.yml](.github/workflows/release.yml) ist ein eigener `v*`-Tagpfad.
  Sein `release`-Job benötigt derzeit nur `build`; daraus folgt keine Abhängigkeit
  von den Tests auf Main oder einer PR. Erforderliche Zielprüfungen für den
  exakten Releasecommit und das tatsächlich verteilte Profil vor Upload/
  Veröffentlichung als Jobabhängigkeit oder geprüftes exaktes vorhandenes
  CI-Ergebnis anschließen. Ein bloß gleicher Branchname genügt nicht.
  Im Taglauf den aufgelösten Commit verwenden, auch bei annotiertem Tag;
  jeder Build-/Test-/Artefaktbeleg nennt seinen tatsächlichen Sourcecommit.
  Der abschließende Gateentscheid bezieht sich auf den aufgelösten Releasecommit.
  Ältere gültige Belege nur mit nachgewiesener unveränderter relevanter
  Source-/Konfigurations-/Testbasis übernehmen, wie im gemeinsamen Paketnachweis
  geregelt; einen alten Test nicht als neue Ausführung deklarieren. Bei neuen
  Releasebytes gelten zusätzlich die tatsächlichen Paket-/Ladeprüfungen unten.
  Bei Ergebnisübernahme Repository, Workflowstand, Ereignis-/Trustkontext,
  relevante Matrixrevision und tatsächliche Testcases prüfen. Fremdes Checklabel
  oder ungeprüfte vom Kandidaten hochgeladene Quittung nicht akzeptieren.
- [ ] Repositorymatrix im Releasegate prüfen und für neue Funktionen explizit
  unterscheiden: bereits universell belegte unabhängige Komponente, vollständiger
  produktiver Workflow oder offen/inaktiver Draft. Kein neues universelles
  Produktversprechen ohne erforderliche Zielbelege. Windows-Paketbau bleibt
  bedarfsabhängig; wird er für den neuen Produktpfad nötig, gehören echte Worker-,
  PG-/pgvector-/DLL-/Installationsbelege dazu, nicht nur eine weitere Matrixzeile.
- [ ] Zusätzliche Package-/Smokechecks verwenden vorab qualifizierte Definitionen;
  kein erneuter Startup-Q1-Lauf. Bereits geprüfte native Ergebnisse nur übernehmen,
  wenn Source, Features, Toolchain, Target und ausgelieferte Artefaktbytes passen.
  Releaseartefakte müssen zu den Nachweisen gehören, auch bei separatem Rebuild.
  Den konkreten Aufbau eindeutig wählen: entweder getestete unveränderliche
  Artefakte übernehmen oder die neu gebauten Releasebytes mit ihren eigenen
  nötigen nativen Paket-/Lade-/Smoketests belegen. Gleicher Commit/Compiler
  allein garantiert keine identischen Bytes oder fehlende Hostabhängigkeiten.
  Die Freigabeprüfung vor GitHub-Release-/Assetpublikation anschließen; ein
  privates CI-Zwischenartefakt zur Prüfung ist noch keine Produktfreigabe.

**Abnahme:** Tag ohne belegte Abdeckung des Releasecommits, fehlender Pflichtzielbeleg, falsche
Artefaktchecksumme oder abweichendes Featureprofil lässt keine Veröffentlichung
mit entsprechender Supportzusage zu. Vorhandener freigegebener Produktumfang
kann weiter ausgeliefert werden, soweit keine neue aktive ungeprüfte Funktion
enthalten ist und alle geltenden Releasegates erfüllt sind.

#### V350-E8 — End-to-End-Gateabnahme und nachvollziehbare Zuständigkeit

- [ ] Für E1–E7 im bestehenden Einführungspaket aufzeichnen: exakter Einstieg,
  tatsächlicher Consumer, Verantwortlicher, notwendige Matrix-/B1-/B2-Referenzen,
  Stopstelle und wahrer Prüfumfang. Ein nicht vorhandener unterstützter CLI-
  Deploybefehl wird nicht erfunden; interne Aufrufer direkt am echten Trait/
  Facadepfad prüfen. Ein fehlender Owneranschluss bleibt als Blockade sichtbar.
- [ ] Mindestens folgende negative Fälle am jeweiligen echten Gate belegen:
  fehlendes Zielergebnis (E2), untrusted Herkunft (E3), unzulässige Auswahl bei
  direkter Aktivierung ohne Preview/optionale Pins sowie veraltete Generation
  (E4), inkompatible Originalpins (E5),
  falsches shipped Paket ohne Startuprequalifikation (E6), Tag ohne passende
  qualifizierte Ergebnisse (E7). Technische Ablehnungslogik mit realen Test-
  oder Preparepfaden prüfen, keine produktiven Writes oder echten Releases
  allein zur Demonstration auslösen.
  Zusätzlich neue Matrixbytes unter alter ID, konkurrierende Aktivierung,
  verlorenes Commit-ACK und fehlende gepinnte Artefakte prüfen. Der zulässige
  Readback darf den ursprünglichen Erfolg bestätigen; er erzeugt keinen zweiten
  Effekt. Eine angefangene Veröffentlichung nach Timeout weder pauschal als
  gescheitert noch pauschal als abgeschlossen ausgeben.
- [ ] Positive Gegenfälle prüfen: mehrere zulässige Profile desselben Targets
  (01a), begründeter Nachweisreuse unter gleichem relevanten Stand (E2), gültige
  direkte Aktivierung ohne Vorschau/Pins (E4) und Resume mit unverändert gültigem
  Originalprofil nach einer nur für neue Tasks geltenden Matrixänderung (E5).
  E6 übernimmt passende shipped Nachweise ohne zusätzliche installierte Q2;
  ein spezifischer authored Vertrag erhält weder eine künstliche Windowspflicht
  noch eine neue zusätzliche Approvalstufe.
- [ ] Ein erfolgreicher neuer universeller Paketpfad verbindet E1–E7 soweit
  betroffen; unabhängige Pure-Komponente braucht keinen künstlichen kompletten
  Produktrelease. Nicht betroffene Gatefälle begründen. Gemeinsam genutzte
  Prüflogik darf einen passenden Beleg wiederverwenden, aber verschiedene
  Trustgrenzen und Writer nicht aufgrund ähnlicher Methodennamen gleichsetzen.

**Abnahme:** Scopeentscheidung, CI-Resultate, B1-Freigabe, B2-Publikation und
Release erlauben keine erfolgreiche Universalitätsbehauptung trotz fehlender
Pflichtbelege. Der Einführungseintrag trennt verbindliches menschliches Review
von tatsächlich maschinell erzwungenen Regeln. Alle benötigten unterstützten
Wege sind verbunden; offene Bestandslücken bleiben getrennt dokumentiert.

### Verbindliche Störfall-Abnahme im betroffenen Paket

Diese Fälle ergänzen E8 und die jeweiligen Hauptschritte. Nur tatsächlich
betroffene Fälle am vorhandenen Owner prüfen, keine neue Dauermonitoring- oder
Testplattform aufbauen. Jede technische Korrektur braucht einen geeigneten
Callerbeleg; ein theoretisch besprochener Fehlerfall allein genügt dafür nicht.

| Vorhersehbarer Fehler | Verbindliche Reaktion und Abnahmekriterium |
| --- | --- |
| Matrix/Profil wird unter alter ID verändert oder Pflichtziel entfernt | Inhaltsidentität und Basisvergleich erkennen die Änderung; keine alte Freigabe auf neue Bytes übertragen. Ausdrücklich geänderter Scope läuft durch vorhandenes Vertragsreview. |
| Matrixparser akzeptiert doppelte Keys, ungültige Version oder ungeklärtes Pflichtfeld | Betroffenes Profil bleibt ohne Freigabe; Fehler ist lokalisierbar, weder Defaultwert noch spätere Runtimeausnahme kaschiert ihn. |
| Native Runner fehlen oder ihre Images ändern relevante Voraussetzungen | Gleichwertigen bereits belegten Pfad verwenden oder Zielabnahme offen halten. Ersatz durch `cargo check`/Mock/Skip ist keine Lösung; unabhängige belegte Arbeit bleibt weiter möglich. |
| Neue Source-/Feature-/Abhängigkeitseingaben entstehen nach dem Test | Gültigkeit der betroffenen Belege erneut bestimmen; nur geänderte Claims nachprüfen. Tatsächlichen Belegursprung, neuen Kandidatenstand und Ergebnis der Übertragungsprüfung getrennt erhalten. |
| Parallelaktivierung oder verlorenes Commit-ACK | Eine vorhandene CAS-/Original-ID entscheidet; Konflikt oder read-only Readback statt Doppelpublikation. Bereits bestätigte Effekte nicht wegen Beobachtungsfehler wiederholen. |
| Neuer Writer emittiert vor vollständigem Readeranschluss oder ein altes Binary wird zurückgerollt | Neuen Profilcutover beziehungsweise inkompatiblen Rückweg blockieren. Vorherige gültige Tasks behalten ihre Originale, keine alten Records umschreiben. |
| Gepinnte Artefakte fehlen nach Cachebereinigung | Exakte Originalbytes aus vorhandener vertrauenswürdiger Retention wiederherstellen oder Fortsetzung blockieren. Kein neues Build/Latestartefakt unter der alten Identität unterschieben. |
| OS-/Dienstkontext, Mount oder Secretstore ändert sich nach Vorbereitung | Aktuelle technische Grenze vor Dispatch/Operation prüfen; fehlende Fähigkeit liefert regulären Fehler. Keine Key-Neuerzeugung über vorhandenen verschlüsselten Daten, keine Policylockerung und kein Rematching als Tier 2. |
| Release übernimmt nur grünes Checklabel, falsches Artefakt oder nicht passenden Workflow | Publikation scheitert an Source-/Matrix-/Profil-/Workflow-/Artefaktbezug. Unbeteiligte alte Belege werden nicht pauschal ungültig, ersetzen aber keinen fehlenden Pflichtbeleg. |

### Audit der Matrix-Unterpakete und Enforcementpfade — 2026-11-16

Der Plan wurde gegen die tatsächlichen Quellen am oben genannten HEAD und die
v3-/v3.5-Verträge geprüft. Unterpakete bleiben offen; dieser Review betrifft
ihren Entwurf, keine bereits durchgeführte Gate- oder Plattformabnahme.

| Unterpaket | Prüfung und Ergebnis dieser Korrektur |
| --- | --- |
| V350-01a | Globale Triple-Eindeutigkeit hätte zulässige mehrere Profile verhindert. Ziel- und Profilverzeichnis getrennt, Profilidentität präzisiert und selbstgesetzte Supportstatus von vertrauenswürdigen Belegen getrennt. |
| V350-01b | Build-/Testharnessabhängigkeiten von der tatsächlich zugesagten Runtime getrennt. Plattformgerechter Versionsvergleich, disjunkte Bereiche und unbekannte Grenzen ausdrücklich berücksichtigt. |
| V350-01c | Untere Grenztests bleiben erforderlich; Endpunktläufe allein sind kein Beweis jeder Zwischenversion. Bereichsbegründung und betroffene Architektur-/Vertragscases ergänzt. |
| V350-01d | Generierten Markdownstand prüfen; Matrix-/Gateverengung im Basisvergleich sichtbar machen. Statische Vertragsprüfung von authentischen CI-Resultaten getrennt, keine behauptete vollständige YAML-Semantik durch Regex. |
| V350-E1 | Menschliches Review und technische Gitdurchsetzung bleiben unterschieden. Matrix-/Checker-/Workflowänderungen dürfen ihre eigenen Verpflichtungen nicht unbemerkt entfernen. Kein neuer Genehmigungsdienst. |
| V350-E2 | Verschiedene Ereignisse dürfen unterschiedliche zusätzliche Testumfänge haben; gemeinsamer Mindestpflichtumfang, genaue Sourceidentität und vertrauenswürdige Workflowresultate zählen. Skips/Nullcases bleiben keine Belege. |
| V350-E3 | `record_pure_component_approval` ist test-only; shipped Writer verlangt natives Publicationtoken. Fehlenden authored Producer nicht durch Testhelfer oder S-Label ersetzen. Windowspflicht nur für den tatsächlich universellen Scope. |
| V350-E4 | Der Preparepfad gleicht vor der Read-only-Transaktion bereits committeten Runtimezustand ab; keine pauschale Zustandslosigkeit behaupten. Gültige direkte Aktivierung ohne Preview bleibt zulässig, illegale Auswahl scheitert auch ohne optionale Pins. |
| V350-E5 | Retained Originalprofil bleibt erhalten, aktuelle Matrix betrifft neue Auswahl. Aktuelle Kernelpolicy und tatsächliche Hostfähigkeit bleiben unabhängig live. Keine allgemeine Crashresume-/Artefaktersatzgarantie behauptet. |
| V350-E6 | `boot` ist ein realer Startupanschluss, kein Beweis fertigen Transfers. Sollverhalten und Iststatus getrennt; shipped Transfer bleibt vorqualifiziert, ohne installierte Q1-/Behavior-/Q2-Wiederholung. |
| V350-E7 | Tag auf Commit auflösen, Trustkontext/Workflow/Matrixbezug prüfen. Getestete immutable Artefakte übernehmen oder eigene Releasebytes prüfen; gleicher Sourcecommit genügt nicht als Byteidentität. |
| V350-E8 | Negativfall ist unzulässige Auswahl ohne Vorschau/Pins, nicht deren bloßes Fehlen. Positive Gegenfälle für Profilvielfalt, direkte Aktivierung, Nachweisreuse und Originalpins ergänzen. |

Vorhandene Interfaces wurden einschließlich Feature-/Testgates betrachtet;
Datei- oder Funktionsnamen allein etablieren keinen produktiven Caller. Neue
Schema-/CLI-/Runtimefelder bleiben Entwurfsarbeit im zuständigen Owner.
Alle vier vorgeschlagenen neuen Dateien sind weiterhin nur geplant. Dieses
Audit führt keine Builds, DBtests, CI-/Cloudläufe oder Releases aus und verändert
keine der verlinkten Implementierungen.

## Schrittaudit: Logik, v3/v3.5 und tatsächliche Anschlüsse — 2026-11-16

Alle neun Schritte wurden als Plan auditiert und präzisiert. Die vorhandenen
Schnittstellen sind Inspektions-/Erweiterungsstellen, keine fertige Plattform-
Enforcement-API. Quellenbefunde beziehen sich auf den oben genannten HEAD mit
lokalen Änderungen; fremde parallele Arbeit wurde weder geändert noch abgenommen.

| Schritt | Geprüfter Vertrag / tatsächliche Quelle | Ergebnis nach Korrektur |
| --- | --- | --- |
| V350-01 | Entwicklungspolitik; v3.5-Ownership; V3.51-Geltungsregeln, oben verlinkt | Einführung braucht einen konkreten Review-/Freigabepfad, nicht nur ein Datum. Sollziele, belegte Unterstützung und tatsächlicher Produktumfang getrennt; keine Unix-Voraussetzung als Universalität tarnen. |
| V350-02 | [PR-Vorlage](.github/pull_request_template.md); [kanonische Entwicklungsanleitung](.agents/skills/reborn-feature/SKILL.md) und [ihre bestehende Kopie](.claude/skills/reborn-feature/SKILL.md); Entwicklungspolitik zur Nachweiswiederverwendung | Vorlage existiert, erzwingt aber keine Plattformprüfung. Direkte Integration und authored Änderungen einbezogen; keine Blankettests aus vorhandenen Checkboxen ableiten. Synchronisierung ist künftige Arbeit; die Existenz beider Kopien beweist keine aktuelle Inhaltsgleichheit. |
| V350-03 | [PlatformInfo](crates/brassclaw_common/src/platform.rs); [RetainedRecipeInstruction](crates/brassclaw_engine/src/memory/retained_instruction.rs) | PlatformInfo ist Agent-/Promptidentität, kein ABI-Prober. Retained IBS wählt weder latest noch lädt es selbst native Artefakte. Technische Erkennung und Auswahl nur im tatsächlichen Runtime-/Katalogowner ergänzen; relevanten transitiven Pfad prüfen. |
| V350-04 | [InputContract](crates/brassclaw_skills/src/value_contract.rs); [LocalFilesystem](crates/brassclaw_filesystem/src/local.rs); [Workerauflösung](crates/brassclaw_monty_host/src/process.rs); vier Komponentenguides | Fachliche Entscheidungen bleiben PythonCode; technische Serialisierung/Integrität darf Rust bleiben. Native Primitive, Bindings und effektfreier Preload getrennt; Pure Approval und fehlende Flowunterstützung nicht durch neue Rust-Workflows umgehen. |
| V350-05 | [B1](Repair_bob_1_v3_at_k3.md), [B2](Repair_bob_2_v3_at_k3.md), [B3](Repair_bob_3_v3_at_k3.md), V3.51 und Statusindex | Bedarf löst einen vollständigen betroffenen Pfad aus, keine Gesamtmigration. Neuer Consumer erbt keine unbelegte Universalität; reine Bestandserhaltung erweitert nicht automatisch den Scope. Inaktiver Draft/Merge ist keine Aktivierung. |
| V350-06 | [Reborn-Tests](.github/workflows/reborn-tests.yml), [Code-Style-Workflow](.github/workflows/code_style.yml), Entwicklungspolitik | Vorhandene Workflows enthalten Changefilter und bedingte Jobs; Reborn-Tests hat Windowsanteile, aber das ist keine allgemeine native Testabnahme. Ausführungsart, Bedingungen und Architekturbezug prüfen; fehlende Belege nicht durch Jobnamen oder Skips ersetzen. |
| V350-07 | [authored_monty_catalogue.rs](crates/brassclaw_reborn_composition/src/authored_monty_catalogue.rs), [component_deployment.rs](crates/brassclaw_reborn_composition/src/component_deployment.rs), [B2-Leserinventar](docs/reborn/bob2-retained-reader-inventory.md) | Vorhandene Vorbereitung/Aktivierung und genaue Subject-/Formatprüfungen sind echte Anschlüsse, aber keine belegten Plattformfelder. Neue Profile brauchen verbundenen Writer-/Reader-Cutover; historische Bedeutung, A/S und exakte Artefaktpins erhalten. |
| V350-08 | v3.5-Verantwortungsmatrix, Connections-Phasen C/F, bestehender Deploymentpfad | Repositoryreview, CI, authored Approval und Livepolicy getrennt. Konkrete Stopstelle je Arbeitsweg benennen; PR-Template allein genügt nicht. Keine weiteren Rollen, Middleware-Runner oder LLM-Entscheider beim Taskstart. |
| V350-09 | Entwicklungspolitik zu echten Callern, begrenzter Validierung und Abschluss; V350-01/06/07/08 | Eine echte neue Arbeit muss die Einführung belegen; negative Reviewfälle brauchen eindeutige Entscheidungen. Keine künstliche Demo oder Pflicht-Consumer; nicht angeschlossene Wege bleiben offen und verhindern eine umfassende Enforcementbehauptung. |

**Architekturzuordnung:** V350-01/02/03 ergänzen V35-01/02/08; V350-04/05
nutzen die bestehenden Komponenten-/Infrastruktureigentümer; V350-06/09 folgen
V35-05/06/29/30 für echte Caller und Nachweise; V350-07 hängt im betroffenen
Umfang an V35-03/04 und B1/B2; V350-08 erhält V35-22 bis V35-27 für Admission,
Policy, MCP, Settings und Retention. Diese Zuordnung übernimmt keinen offenen
V35-Backlog pauschal und bescheinigt keine Implementierungsfertigstellung.

**Vertiefter Logikreview — 2026-11-16:** Geltungsbeginn, feste Referenzmatrix,
Abschlussentscheidungen, Integration ohne automatische Aktivierung und gemeinsame
Pflichtangaben präzisiert. V350-01 hat keinen Zirkelschluss mit V350-09 mehr;
V350-03 erzwingt kein eigenes Recipe pro Skill und verbietet keine notwendigen
Nachfolgeridentitäten. V350-06 zählt fehlende Belege nicht als abgeschlossene
Validierung; V350-08 erlaubt autorisierte Policyänderungen bei erhaltener
Liveprüfung. V350-09 trennt ein echtes Anwendungsmuster von der notwendigen
Abdeckung aller tatsächlich unterstützten Wege. Die Bedarfsklausel betrifft
Implementierungslücken, nicht die Pflicht, jedes neue Paket zu prüfen.

Die lokale Link-/Dateiprüfung umfasst exakte Groß-/Kleinschreibung; die explizit
genannten Typen werden an ihren tatsächlichen Definitionen geprüft. Eine
Dateiexistenz beweist keine produktive Verdrahtung oder Backendfähigkeit.
Native Semantik ist eine Implementierungs-/Testpflicht, keine im Audit bereits
erworbene OS-Abnahme. Keine Builds, Datenbank-/Remoteprüfungen oder Produktaktivierung
gehören zu diesem Dokumentaudit. Alle neun Umsetzungsschritte bleiben offen.
Der frühere Auditstand mit neun Schritten, 28 Linkzielen und sechs Typen wurde
um V350-01a–d und E1–E8 erweitert. Die neuen Matrix-/Checkerdateien sind ausdrücklich
geplant; ihre Existenz wird nicht behauptet. Die genannten bestehenden Dateien,
Funktions-/Typdefinitionen und Workflowjobs werden gegen den tatsächlichen
Quellstand kontrolliert. Whitespace und abschließender Zeilenumbruch werden
auch direkt am ungetrackten Dateiinhalt geprüft; ein gewöhnliches `git diff`
allein würde eine noch ungetrackte Datei nicht erfassen.
Kontrolle nach dieser Ergänzung: neun Hauptschritte, zwölf konkrete Unterpakete,
67 bestehende lokale Linkziele, 49 Funktions-/Typdefinitionen und neun genannte
Workflowjobs geprüft, ohne fehlende Referenz. Vier neue Matrix-/Checkerdateien
sind als geplante Arbeit separat ausgewiesen und wurden nicht angelegt.

### Ergebnis des Gesamtplanreviews — 2026-11-16

Hauptschritte V350-01 bis V350-09 und Unterpakete 01a–d/E1–E8 wurden zusammen
auf Geltung, Abhängigkeiten, Zuständigkeiten, Interfaces und Abschlussentscheidungen
geprüft. Erweitert wurden Inhaltsidentität/striktes Parsing der Matrix,
Anfangsbaseline, sichere Referenzauflösung, relevante Runnerdrift, atomare
Publikationsbasis, Original-ID-Readback, Reader-vor-Writer-Rollout, begrenzter
Rollback, Artifactretention und die Übertragung unveränderter Belege zwischen
Sourcecommits. Diese Regeln sind in den zugehörigen Paketen verbindlich;
Störfallabnahme ist Bestandteil ihrer Abnahme, kein zusätzliches Produkt.
Der Abschlusscheck dieser Fassung bestätigt neun Hauptschritte, zwölf eindeutige
Unterpakete, 67 existierende lokale Linkziele mit exakter Schreibweise,
49 vorhandene referenzierte Definitionen, neun existente Workflowjobs und vier
weiterhin nur geplante neue Dateien. Whitespace am tatsächlichen Dateiinhalt
ist geprüft; aus dieser Dokumentprüfung folgt kein Laufzeit-/Releasebeleg.

Die Roadmap garantiert keine absolute zukünftige Fehlerfreiheit. Noch fehlende
native OS-/ABI-/Mindestversionsbelege, offene Schema-/Writer-/Readerunterstützung
und die konkrete spätere Implementierung können nur am jeweils tatsächlichen
Source-/Artefaktstand abgenommen werden. Alle Umsetzungsschritte bleiben offen.

## Reihenfolge, begrenzter Aufwand und Abschluss

V350-01/02 führen Regeln und Scope ein. V350-03/04/06/08 gelten danach für jedes
betroffene neue Paket mit den jeweils erforderlichen Prüfungen und zulässigem
Nachweisreuse. V350-05 wird ausschließlich durch einen konkreten Lückenbedarf
ausgelöst; V350-06 belegt auch neue Funktionen ohne solche Bestandslücke.
V350-07 wird erweitert, soweit
strukturierte Geltung/Artefaktauswahl im betroffenen Pfad nötig ist. V350-09
prüft die tatsächliche Einführung. Es gibt keinen Zwang, vor der nächsten
Featurearbeit alle Altkomponenten oder den gesamten B1/B2/B3-Backlog umzubauen.
V350-06 und V350-08 müssen die vorhandenen Prüf-/Stopstellen für den ersten
betroffenen Pakettyp festlegen, bevor dessen universelle Veröffentlichung
abgenommen wird. V350-07 ist kein nachträgliches optionales Review, wenn neue
Runtimegeltung ohne diese Unterstützung nicht zuverlässig prüfbar wäre.

| Schritt | Voraussetzung und getrenntes Ergebnis |
| --- | --- |
| V350-01 | Mit V350-02/08 den Einführungspunkt und Mindestweg gemeinsam festlegen; Ergebnis ist der geltende Scopevertrag. |
| V350-02 | Begriffe aus V350-01; Ergebnis sind angeschlossene Vorgaben/Vorlagen und betroffene ausgelieferte Anleitungen. |
| V350-03 | Scopevertrag; je Paket vor Implementierung den relevanten Pfad, Reuse und Bedarf bestimmen. |
| V350-04 | Paketentwurf aus V350-03; Umsetzung wartet auf tatsächlich benötigte Voraussetzungen aus V350-05/07. |
| V350-05 | Nur konkreter Bedarf aus V350-03/04; Abschluss benötigt vollständigen betroffenen Pfad und echte Belege aus V350-06. |
| V350-06 | Testauswahl ab V350-03 vorbereiten; Ausführungsbelege beziehen sich auf vorhandene Implementierung und eingefrorenen relevanten Stand. |
| V350-07 | Bei benötigtem Format-/Gateanschluss früh mit B1/B2 entwerfen; vollständiger Consumeranschluss vor dessen Aktivierung. |
| V350-08 | Mindest-Reviewweg schon zur Einführung definieren; konkrete Paketabnahme erst nach allen erforderlichen V350-04/05/06/07-Gates. |
| V350-09 | Nach Regelanschluss die reale Anwendung und Wegabdeckung belegen; kein Vorlauf einer kompletten Bestandsmigration erforderlich. |

Die konkrete Einführung erfolgt in dieser Reihenfolge:

1. V350-01a/b legt Ziele, Profile, abgeleitete Grenzen und explizite offene Werte
   fest; V350-01c ordnet die erforderlichen tatsächlichen Belegpfade zu.
2. V350-01d und E1/E2 verbinden Repository-/CI-Prüfung, während E3/E4 den
   benötigten B1-/B2-Profilentwurf mit den realen Writers/Readers verbinden.
   E3/E4 dürfen keinen unqualifizierten aktiven Graphen als Testvoraussetzung nutzen.
3. E5 verbindet alle von diesem Entwurf betroffenen Consumer; E6/E7 verbinden
   die konkrete Paket-/Releasegrenze, soweit die neue Arbeit diese berührt.
   Erst danach den jeweils vollständigen Profilcutover erlauben.
4. E8 und V350-09 belegen die tatsächliche Wegabdeckung und erste Anwendung;
   den Geltungsbeginn nach V350-01 gemeinsam mit dem verfügbaren Mindestweg
   festhalten. Bei noch offenen technischen Anschlüssen deren Freigabeumfang
   ausdrücklich blockiert lassen; keinen flächendeckenden Enforcementabschluss
   allein aus Matrixdatei, Template oder einem grünen CI-Sammeljob ableiten.

Der zunächst kleine Einführungsumfang umfasst Vorgaben, Vorlagen und den
vorhandenen Reviewweg. Nötige Runner-, Schema-, Adapter- oder Produktreparaturen
sind zusätzlicher konkreter Aufwand und dürfen nicht als bloße Dokumentationsarbeit
ausgegeben werden. Eine erschlossene Lücke kann erhebliche gemeinsame
Voraussetzungen betreffen; die Bedarfsklausel verspricht keine konstante Patchgröße.

Dieser Plan ist eingeführt, wenn neue Arbeit die Regeln verbindlich durchläuft,
erforderliche Nachweise über vorhandene Gates einbringt und fehlende native
Voraussetzungen als konkrete Blockade behandelt werden. Danach bleibt die
Regel dauerhaft gültig. Alle alten Plattformlücken zu beseitigen oder laufende
Tasks allgemein zwischen Betriebssystemen migrieren zu können, gehört nicht
zu seiner Abschlussbedingung.
