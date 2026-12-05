# ADR 0013: Sternwarte-451 steht unter GPL-3.0-or-later und ist ein privates, nicht kommerzielles Projekt

- **Status:** Angenommen
- **Datum:** 09.08.2026 (GPL-3.0-or-later seit dem ersten Commit); 26.09.2026 (vollständiger Lizenztext, Herkunftsangaben korrigiert, Haftungsabschnitt im README)
- **Entschieden von:** Marek
- **Belege:** 304e1e0, db2e534, 97e6097, e3410f6 (Plan, Abschnitt „Sicherheitsrunde“, S6 und S8), 888ccfd, 0d18459, a08f8d9, eba9ef2, 1537e07, `LICENSE`, `NOTICE`, `README.md` (Abschnitte „Herkunft und Dank“, „Haftung und Sicherheit“, „Liability and safety“), `app/src/lib/notice.ts` (`footer`), `app/src/lib/docs.test.mjs`, `BACKLOG.md` (Abschnitt „Vor einer Veröffentlichung“), Arbeitsnotizen vom 09.08. und 26.09.2026 (lokal)

## Kontext

Die Signal- und Diagnosedefinitionen des Projekts stammen zum Teil aus offenen Projekten: aus OVMS
(Fahrzeugmodule `vehicle_smarted` und `vehicle_mercedesb250e`) und aus ED_BMSdiag von
MyLab-odyssey. ED4scan und weitere Projekte dienten als Referenz (`README.md`, `NOTICE`).

Der erste Commit (304e1e0, 09.08.2026) stellte das Repo unter GPL-3.0-or-later, mit der
Begründung, es sei aus GPLv3-Projekten abgeleitet (OVMS, ED_BMSdiag, ED4scan). `LICENSE` enthielt
nur einen Kurzhinweis und den Vermerk, den vollständigen Text vor einer Veröffentlichung
einzufügen. Am 26.09.2026 kam der vollständige GPL-3.0-Text nach `LICENSE`, der Kurzhinweis nach
`NOTICE` (db2e534). Gut eine Stunde später korrigierte 97e6097 die Herkunft: OVMS und ED_BMSdiag
stehen unter der MIT-Lizenz, die verlangt, Urheber- und Lizenzhinweis mitzugeben.

Am selben Tag entschied Marek die Sicherheitsrunde. Ihr Plan sieht einen Haftungsabschnitt im
README nach einer internen Vorlage vor (e3410f6, S8). Zur Haftung gibt es eine interne Abwägung;
sie liegt nicht im Repo, `docs/haftung/` steht seit 97e6097 in `.gitignore`.

## Entscheidung

1. **Lizenz des Projekts:** GPL-3.0-or-later, vollständiger Text in `LICENSE` (db2e534).
   `README.md` nennt sie unter „Herkunft und Dank“ und im Absatz „Lizenz.“ des Haftungsabschnitts.
2. **Fremdmaterial:** Übernommene Definitionen (CAN-IDs, Skalierungen, Diagnoseadressen und
   Kennungen) aus OVMS und ED_BMSdiag stehen unter MIT. `NOTICE` gibt beide Copyright- und
   Lizenzhinweise im Wortlaut wieder (97e6097) und hält fest, dass ED4scan und die übrigen im README
   genannten Projekte nur als Referenz dienten, ohne übernommenen Code. Klartexte aus fremden
   Codelisten kommen ins Repo nur als eigene Paraphrasen, die Xentry/DAS-Datenbank bleibt außen
   vor ([ADR 0008](0008-klartexte-je-steuergeraet.md)).
3. **Charakter des Projekts:** Sternwarte-451 ist ein privates, nicht kommerzielles
   Freizeitprojekt, ohne Einnahmen, Spenden, Werbung und Datenerhebung (`NOTICE`, `README.md`,
   97e6097). Die Software wird unentgeltlich überlassen (Haftungsabschnitt).
4. **Haftungsabschnitt im README:** Seit 0d18459 (S8) steht „Haftung und Sicherheit“ auf Deutsch,
   darunter „Liability and safety“ auf Englisch: was die Werkzeuge tun, experimenteller Stand, nur
   am stehenden Fahrzeug, Folgen des Löschens, Reifendruck, Hochvolt, veränderte Fassungen,
   Haftung, Marken, Lizenz, Kontakt. Der Absatz „Haftung.“ nennt §§ 521, 523, 524 BGB und ergänzend
   die Ziffern 15 bis 17 der GPL. Seit a08f8d9 heißt das Projekt dort durchgehend
   „Sternwarte-451“. `app/src/lib/docs.test.mjs` hält die Absätze, den deutschen Abschnitt vor dem
   englischen und dessen Entsprechung fest.
5. **Verweis aus der App:** Der Starthinweis endet mit „Lizenz, Haftung und Herkunft: siehe
   README.“ (`notice.ts`, 888ccfd).

## Konsequenzen

**Gewinn:**

- Die Hinweispflicht der MIT-Lizenz ist erfüllt, die Herkunft der übernommenen Definitionen ist
  nachlesbar.
- Wer eine veränderte Fassung weitergibt, muss sie nach der GPL als verändert kennzeichnen; der
  Absatz „Veränderte Fassungen.“ baut darauf auf.
- Ein Test schlägt an, wenn ein Pflichtabsatz der Haftungstexte fehlt.

**Kosten und Risiken:**

- Der ursprüngliche Grund für die GPL, die Ableitung aus GPLv3-Quellen, ist mit 97e6097 entfallen.
  Ein neuer Grund ist nicht schriftlich festgehalten.
- „Nicht kommerziell“ beschreibt das eigene Projekt. Die GPL erlaubt Dritten die kommerzielle
  Nutzung und Weitergabe.
- Die Lizenz steht in `LICENSE`, `NOTICE` und `README.md`. `app/package.json`, die beiden
  `Cargo.toml` und die Quelldateien nennen sie bisher nicht (Stand HEAD f4db5c2).
- Offene Punkte vor einer Veröffentlichung laut `BACKLOG.md`: Impressum klären, Privathaftpflicht
  schriftlich anfragen, optional anwaltliche Durchsicht der Haftungstexte, den Satz zum
  Mercedes-Stern aus dem README streichen (Markenrecht) und die smart-Zeichnung eigenständig neu
  zeichnen, weil sie eng an ein Stock-Icon angelehnt ist. Die fremden Vorlagenbilder liegen nur
  lokal (`.gitignore`, eba9ef2).

## Erwogene Alternativen

Keine belegt erwogen. Am 09.08.2026 galt die GPL als zwingend (304e1e0); nach der Korrektur vom
26.09.2026 blieb sie, ohne dass eine Abwägung festgehalten ist.

## Neu prüfen, wenn

- das Repo veröffentlicht werden soll: Lizenzwahl ausdrücklich bestätigen, weil der ursprüngliche
  Grund entfallen ist, und die Punkte aus `BACKLOG.md` erledigen.
- Code aus einem weiteren Projekt übernommen wird; dann dessen Lizenz prüfen und `NOTICE` ergänzen.
- Geld ins Spiel kommt (Spenden, Werbung, Verkauf). Die Haftungsaussage im README stützt sich auf
  die unentgeltliche Überlassung, `NOTICE` und README müssten angepasst werden.
