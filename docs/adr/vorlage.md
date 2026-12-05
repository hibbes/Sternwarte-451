<!--
Vorlage für Architekturentscheidungen der Sternwarte-451. Datei kopieren als
NNNN-kurztitel.md (nächste freie Nummer, vierstellig), diesen Kommentar löschen.

Für das ganze ADR gilt:
- Jede Aussage über Code, Commits, Daten und Vorfälle mit Beleg (Commit-Hash, Datei, Funktion).
- Zitate von Marek nur wörtlich, Zahlen immer mit Datum („Stand TT.MM.JJJJ“).
- Das Repo soll öffentlich werden. FIN, IP-Adressen, Hostnamen aus dem Heimnetz, Reifensensor-IDs,
  Kilometerstände und Passwörter bleiben draußen; Beispiele sagen „ein mDNS-Name (*.local)“ oder
  „die Adresse des OVMS im lokalen Netz“.
- Die interne Haftungsabwägung (`docs/haftung/`, nur lokal) wird nur als vorhanden erwähnt.
-->
# ADR NNNN: Titel als Aussage

- **Status:** Vorgeschlagen | Angenommen | Abgelöst durch ADR NNNN
- **Datum:** TT.MM.JJJJ (Tag der Entscheidung, belegt aus Commit oder Notiz)
- **Entschieden von:**
- **Belege:** Commits, Dateien mit Funktion, Specs und Pläne unter `docs/superpowers/`, Arbeitsnotizen (lokal, mit Datum)

## Kontext

Welches Problem lag vor? Welche Rahmenbedingungen galten: Fahrzeug und Steuergerät (Zündung an
oder aus, Bus wach oder schlafend), OVMS-Firmware und ihre Grenzen, Sicherheit und Haftung am
Fahrzeug, Privatsphäre (FIN, Zugangsdaten, Heimnetz)? War ein Vorfall am Auto oder am OVMS der
Anlass, was ist passiert (Datum, Uhrzeit, Firmwarestand)?

## Entscheidung

Was gilt ab jetzt? In ganzen Sätzen und mit den Stellen im Code, an denen die Entscheidung
umgesetzt ist (Datei und Funktion, bei Daten die JSON-Tabelle, beim Plugin `tpms451.js`).

## Konsequenzen

**Gewinn:** Was wird leichter oder sicherer, für das Auto, das OVMS oder die Nutzer?

**Kosten und Risiken:** Was wird schwerer, welche Fallen bleiben? Was ist nur an einem Fahrzeug
oder mit einer Firmware erprobt?

## Erwogene Alternativen

Je Alternative ein Punkt: was sie gewesen wäre und warum sie nicht gewählt wurde. Nur, was
belegbar erwogen wurde (Spec, Plan, Notiz, Commit); sonst „Keine belegt erwogen.“

## Neu prüfen, wenn

Bedingungen, unter denen die Entscheidung wieder auf den Tisch gehört, etwa eine neue
OVMS-Firmware, weitere Fahrzeuge oder die Veröffentlichung des Repos (optional).

## Nachträge

Datierte Präzisierungen nach der Annahme, je Eintrag Datum, wer und Beleg (optional).
Eine Entscheidung, die dieses ADR umwirft, wird ein neues ADR.
