# ADR 0005: Die App liest ab Werk nur, Löschen braucht Freischaltung, Stillstand und Befund

- **Status:** Angenommen
- **Datum:** 20.08.2026 (Nur-Lesen ab Werk), Löschschutz der Sicherheitsrunde 26.09.2026
- **Entschieden von:** Marek
- **Belege:** 70816f8; Sicherheitsrunde S2, S3, S4, S6, S8 im Plan
  `docs/superpowers/plans/2026-09-26-rdks-erweiterung.md` (e3410f6); 63f238e, 2d38491,
  c1e0de0, 5c7c239, 888ccfd, 0d18459, 5a012b4, fedd3a5, f1ae64f, a2ad9fc, ae35f0d, 1537e07;
  `app/src/routes/+page.svelte` (`canWrite`), `app/src/lib/writegate.test.mjs`,
  `app/src/lib/notice.ts`, `app/src/lib/notice.test.mjs`,
  `app/src-tauri/src/commands.rs` (`clear_run()`), `app/core/src/ovms.rs` (`guarded_session()`)

## Kontext

Die Design-Spec vom 13.08.2026 nahm das Löschen des Fehlerspeichers (Dienst 0x14) als
milden aktiven Schritt mit Bestätigung auf und schloss Flashen, Codieren und Aktortests aus.
Löschen behebt keinen Fehler und vernichtet Kilometerstand, Häufigkeit und Zeitangaben, die
eine Werkstatt braucht. Mit 70816f8 kam das Löschen am 20.08.2026 in die App; die
Arbeitsnotiz hält dazu Mareks Wunsch fest, die App für Tester ab Werk nur lesen zu lassen
(„Alpha-Sicherheit“). Am 26.09.2026 legte Marek in der Sicherheitsrunde fest, wie das
Löschen weiter abgesichert wird. Grundlage war eine interne Haftungsabwägung außerhalb des
Repos.

## Entscheidung

Ab Werk liest die App nur. Löschen (UDS `14 FF FF FF`, KWP `10 92` und `14 FF 00`) geht
nur durch alle folgenden Stufen:

1. **Schalter „CAN-Write“.** Löschknöpfe und „Alle Fehler löschen“ erscheinen erst, wenn der
   Schalter umgelegt ist. Das Einschalten fragt im App-Fenster nach (Schreibzugriff, nur am
   stehenden Fahrzeug), das Ausschalten wirkt sofort (63f238e). Der Schalter wird nie
   gespeichert und steht bei jedem Start auf Nur-Lesen; `writegate.test.mjs` prüft das.
2. **Rückfrage je Löschvorgang** im App-Fenster, „Abbrechen“ hat den Fokus, Escape bricht ab;
   der Text nennt, was verloren geht (`clearQuestion()`). Für sicherheitsrelevante
   Steuergeräte gilt zusätzlich [ADR 0006](0006-sicherheitsrelevante-module-und-airbag.md).
3. **Stillstand in derselben Sitzung.** Die Löschsitzung liest zuerst
   `metrics list v.p.speed` und macht nur bei 0 mit Einheit weiter; nach dem frischen Lesen
   misst sie ein zweites Mal (2d38491, 5a012b4). Fährt das Auto, ist der Wert undeutbar oder
   fehlt die erste Zeile nach 20 s, endet die Sitzung mit `exit` vor jedem Löschbefehl. Die
   Zeitgrenze deckt alle Stufen (fedd3a5).
4. **Frisch gelesen, nur Gezeigtes.** In der Löschsitzung liest die App jedes Modul neu. Kam
   keine Fehlerliste, bleibt das Modul ungelöscht und die Karte unverändert. Steht darin ein
   Eintrag, den die Karte nicht zeigt, bleibt das Modul ungelöscht, und die Karte zeigt den
   neuen Stand (5a012b4, `clear_run()`).
5. **Befund vor dem Löschen.** Aus dieser Antwort speichert die App
   `befunde/<Zeitstempel UTC>_<Gerät>.json` im App-Datenverzeichnis, ohne je zu überschreiben.
   Scheitert das Speichern, geht kein Löschbefehl ans OVMS (c1e0de0). Ob gelöscht wurde,
   meldet die App; der Befund hält den Stand davor fest (5c7c239).
6. **Starthinweis vor der ersten Verbindung.** „Bevor es losgeht“ erscheint mit „Beenden“ und
   „Verstanden“; bis zur Antwort ist die Seite inert, erst danach lädt die App die
   Zugangsdaten (888ccfd). Jede Textänderung erhöht `NOTICE_VERSION`, eine Prüfsumme in
   `app/src/lib/notice.test.mjs` erzwingt das (Stand 23.10.2026: Version 3 nach a2ad9fc und ae35f0d).

„Alle Fehler löschen“ (`clear_all`) durchläuft dieselben Stufen für alle löschbaren Module in
einer Sitzung ([ADR 0003](0003-eine-ssh-sitzung-je-vorgang.md)). Der README-Abschnitt
„Haftung und Sicherheit“ beschreibt den Ablauf auf Deutsch und Englisch (0d18459).

## Konsequenzen

**Gewinn:** Wer die App startet, verändert zunächst nichts am Auto. Jeder Löschvorgang
hinterlässt einen Befund mit Rohantwort, Codes, Status und gelesenen Zeitangaben und trifft
nur Einträge, die die Person auf der Karte gesehen hat.

**Kosten und Risiken:**

- Den Schalter prüft allein die Oberfläche. Das Backend (`clear_dtc`, `clear_all`) setzt
  Sicherheitsklasse, Nur-Lese-Kennung, Stillstand, frisches Lesen und Befund selbst durch.
- Der Stillstand stützt sich allein auf `v.p.speed`. „Nicht fahrbereit“ und „Feststellbremse
  angezogen“ stehen nur als Hinweis im Starthinweis und im README-Abschnitt „Haftung und
  Sicherheit“; die App prüft sie nicht.
- „CAN-Write“ heißt der Schalter der App, `xse canwrite` die OVMS-Einstellung, die schon das
  Lesen braucht (0d18459). f1ae64f entfernte eine Fehlermeldung, die beides vermischte.
- Gelöscht wird je Modul der ganze Fehlerspeicher; gezeigt und im Befund gesichert wird die
  Antwort der Leseanfrage, bei UDS also nur bestätigte Einträge
  ([ADR 0007](0007-nur-bestaetigte-fehler-auslesen.md)).
- Den Live-Test des Ablaufs führt der Backlog als offen (Stand 23.10.2026, 1537e07). Laut
  Arbeitsnotiz vom 23.10.2026 hat Marek an diesem Abend Einträge in Klima, SAM und Lenkung
  einzeln mit der App gelöscht.

## Erwogene Alternativen

- **Löschen mit Bestätigungsdialog, ohne Schalter** (Spec 13.08.2026): am 20.08.2026 durch
  den Schalter ergänzt, auf Mareks Wunsch nach einer App, die ab Werk nur liest.
- **Befund aus der Karte der Oberfläche** (c1e0de0): in 5a012b4 ersetzt, weil er den
  angezeigten Stand abbildete. Seitdem stammt er aus der Löschsitzung selbst.
- **„Alle Fehler löschen“ mit einer Anmeldung je Modul** (70816f8): in 5a012b4 durch
  `clear_all` in einer Sitzung ersetzt.

## Neu prüfen, wenn

- der Live-Test zeigt, dass die OVMS-Konsole `v.p.speed` nicht rechtzeitig ausgibt,
- die App vor einer Veröffentlichung an Dritte geht; dann ist zu klären, ob der Schalter auch
  im Backend gelten soll.
