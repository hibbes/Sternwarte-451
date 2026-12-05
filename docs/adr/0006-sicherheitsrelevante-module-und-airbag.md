# ADR 0006: Sicherheitsrelevante Steuergeräte nur einzeln mit zweiter Rückfrage, Airbag nur lesend

- **Status:** Angenommen
- **Datum:** 26.09.2026
- **Entschieden von:** Marek
- **Belege:** Sicherheitsrunde S1, S2, S9 im Plan
  `docs/superpowers/plans/2026-09-26-rdks-erweiterung.md` (e3410f6, 205cb55); 70816f8, 684681f,
  a8ab985, 63f238e, 8b7a6ac, ecdec36, 5a012b4, a2ad9fc, 888ccfd, 0d18459, 4c7b65c;
  `app/core/data/ecus.json`, `app/src-tauri/src/commands.rs` (`clear_with()`,
  `clear_all_with()`), `app/src/lib/clear.ts`, `doc/steuergeraete_451.md`, `BACKLOG.md`

## Kontext

Bis zum 26.09.2026 behandelte die App jedes Modul gleich: eine Rückfrage, dann Löschen, und
„Alle Fehler löschen“ erfasste jedes Modul mit Einträgen (70816f8). Batterie (BMS) und
Crash-Hochvoltabschaltung (CSHV) waren schon dabei; am 26.09.2026 kamen ESP/ABS und die
elektrische Lenkung hinzu (684681f). Am selben Tag antwortete bei eingeschalteter Zündung
ein Steuergerät auf 0x7A4/0x7A5, sehr wahrscheinlich der Airbag: Dafür sprechen die
Teilenummernreihe und dass er das einzige noch fehlende diagnosefähige Gerät am CAN war
(205cb55, `doc/steuergeraete_451.md`). Löschen ist dort technisch sehr wahrscheinlich
möglich, über denselben KWP-Weg wie bei RDKS und Klima; eine Störung im Airbag-Steuergerät
kann auch die Hochvolt-Crashabschaltung betreffen (`BACKLOG.md`).

Für die Sicherheitsrunde lag eine interne Haftungsabwägung außerhalb des Repos vor.
Marek entschied laut Plan: Sicherheitsrelevante Steuergeräte bleiben löschbar, mit einer
zweiten, eigenen Rückfrage; den Airbag führt die App nur lesend (S9). 888ccfd und 0d18459
nennen beides „Mareks Entscheidung“.

## Entscheidung

1. **Sicherheitsklasse je Modul.** In `ecus.json` tragen Batterie (BMS),
   Crash-Hochvoltabschaltung (CSHV), ESP/ABS und elektrische Lenkung (EPS) `"safety": true`
   (a8ab985).
2. **Zweite Rückfrage.** Bei diesen vier folgt auf Stufe 1 die Stufe 2: „<Gerät> ist
   sicherheitsrelevant. Einträge hier sollten in einer Fachwerkstatt geklärt werden, bevor
   sie gelöscht werden. Trotzdem löschen?“ (`safetyQuestion()`). Erst danach setzt die
   Oberfläche `confirmSafety` (`afterYes()`, 63f238e).
3. **Sperre im Backend.** `clear_dtc` lehnt ein solches Modul ohne `confirm_safety` ab, bevor
   eine Sitzung aufgeht (`clear_with()`).
4. **„Alle Fehler löschen“ überspringt sie** und nennt sie in Rückfrage und Abschlussmeldung.
   `clear_all` hat keinen Parameter `confirm_safety` und lehnt die vier im Backend ab
   (`clear_all_with()`, 5a012b4).
5. **Doppelklick-Schutz.** Stufe 2 erschien an der Stelle von Stufe 1, der zweite Klick
   eines Doppelklicks konnte sie bestätigen. Seit ecdec36 zählt ein Klick nur mit Klickzahl
   höchstens 1 und, bei einem Druck auf den Knopf, frühestens 500 ms nach dem Öffnen
   (`confirmCounts()`, `CONFIRM_ARM_MS`); Tastatur zählt immer. In Stufe 2 steht „Abbrechen“
   dort, wo in Stufe 1 „Ja, löschen“ stand.
6. **Airbag nur lesend.** Das Modul 0x7A4/0x7A5 trägt `"read_only": true` (8b7a6ac). Die
   Karte zeigt „Nur lesend“ an der Stelle des Löschknopfs, `clear_dtc` lehnt ab, auch mit
   `confirm_safety` und ohne eine Sitzung zu öffnen, „Alle Fehler löschen“ überspringt es.

Die Sperre hängt am Steuergerät. Starthinweis und README hatten kurz eine Sperre für
Isolationsfehler versprochen; a2ad9fc stellte beide Texte auf die tatsächliche Regel um. Sie
sagen jetzt ausdrücklich, dass Isolationseinträge in anderen Steuergeräten, etwa im
Ladegerät, ohne zweite Rückfrage gelöscht werden.

## Konsequenzen

**Gewinn:** Ein sicherheitsrelevantes Steuergerät wird nur mit Absicht und einzeln gelöscht;
wer `clear_dtc` aufruft, muss `confirm_safety` ausdrücklich setzen. Der Airbag-Speicher
bleibt für die Werkstatt erhalten.

**Kosten und Risiken:**

- Das Backend verlässt sich darauf, dass die Oberfläche `confirm_safety` erst nach Stufe 2 setzt.
- `safety` und `read_only` stehen standardmäßig auf `false` (`#[serde(default)]` in
  `app/core/src/data.rs`): Ein neues Modul ist löschbar, bis es eingestuft ist.
- Isolationseinträge außerhalb der vier Module laufen ohne zweite Rückfrage (a2ad9fc).
- Offen im Backlog (Stand 23.10.2026): die Airbag-Zuordnung von 0x7A4, die Doppelklick-Sperre
  unter WebKitGTK (bisher nur in Chrome geprüft) und Löschen bei SAM, ESP und Lenkung am
  Auto. Laut Arbeitsnotiz vom 23.10.2026 hat Marek die Lenkung einzeln mit der App gelöscht;
  das Ergebnis des Nachlesens hält die Notiz nicht fest.

## Erwogene Alternativen

- **Sicherheitsrelevante Steuergeräte nur lesend, wie den Airbag:** Marek entschied laut
  Plan, dass sie löschbar bleiben, mit zweiter Rückfrage.
- **Sperre je Eintrag (etwa Isolation):** stand kurz in Starthinweis und README; a2ad9fc
  passte die Texte an die Sperre je Steuergerät an.
- **Airbag gezielt von Hand über das OVMS löschen, mit Mareks OK** (Arbeitsnotiz
  26.09.2026): als Weg für den Einzelfall festgehalten, in der App ist dafür nichts gebaut.

## Neu prüfen, wenn

- der Backlog-Wunsch „Airbag-Fehlerspeicher löschen“ (Marek, 26.09.2026, 4c7b65c)
  angegangen wird: eigene Freischaltung, standardmäßig aus; dritte Rückfrage mit
  Airbag-spezifischem Text; eigener Backend-Parameter analog `confirm_safety`; „Alle Fehler
  löschen“ überspringt den Airbag weiter; vorher den Ablauf am Auto mitschneiden; README und
  Starthinweis anpassen. Diese Änderung bekommt ein eigenes ADR.
- ein weiteres Steuergerät mit Sicherheitsbezug in `ecus.json` kommt oder sich die
  Zuordnung von 0x7A4 zum Airbag als falsch erweist.
