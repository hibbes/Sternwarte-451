# Architekturentscheidungen (ADR)

Hier liegen die Architekturentscheidungen der Sternwarte-451, je Entscheidung eine Datei
(Architecture Decision Record, Format nach Michael Nygard). Ein ADR hält fest, was
entschieden wurde, warum, welche Alternativen auf dem Tisch lagen und was die
Entscheidung kostet. Wer an Transport, Löschschutz, Klartexten oder Datenschutz etwas
umbauen will, liest vorher das passende ADR.

**Zu den Belegen:** Die Commit-Kürzel in den ADRs (etwa `90015fb`) stammen aus der privaten
Entwicklungshistorie. Das öffentliche Repo beginnt mit einem bereinigten Startcommit
([ADR 0012](0012-fahrzeugdaten-bleiben-privat.md), Nachtrag 05.12.2026); dort lassen sich die
Kürzel nicht nachschlagen.

## Wann ein ADR?

Für Entscheidungen, die

- das Auto oder das OVMS betreffen: welche Anfragen auf den Bus gehen, wie stark die App
  das Modul belastet, was auf dem Modul läuft (Plugin, `script eval`),
- die Sicherheit beim Löschen berühren (Freischaltung, Rückfragen, gesperrte Steuergeräte),
- Privatsphäre und Zugangsdaten betreffen (FIN, Kilometerstände, Sensor-IDs, Heimnetz),
- den Transport zum OVMS oder den Aufbau der App festlegen,
- sich nur mit Aufwand zurücknehmen lassen oder zwischen mehreren ernsthaften Wegen
  gewählt haben,
- ohne Begründung beim nächsten Umbau wieder rückgängig gemacht würden.

Bugfixes, neue Klartexte und Formulierungen stehen in Commit-Nachricht und `BACKLOG.md`.

## Regeln

- Dateiname `NNNN-kurztitel.md`, Nummer fortlaufend und vierstellig. Vorlage: [`vorlage.md`](vorlage.md).
- Status: `Vorgeschlagen`, `Angenommen` oder `Abgelöst durch ADR NNNN`.
- Ein angenommenes ADR bleibt im Kern, wie es ist. Fasst eine spätere Entscheidung es
  nur genauer, kommt sie als datierter Eintrag in den Abschnitt „Nachträge“ am Ende
  (Datum, wer, Beleg). Wirft eine Entscheidung es um, entsteht ein neues ADR, und das
  alte bekommt nur den neuen Status mit Verweis. Tippfehler und tote Links dürfen
  korrigiert werden.
- Belege nennen: Commits, Dateien mit Funktion, Specs und Pläne unter `docs/superpowers/`,
  Arbeitsnotizen (lokal) mit Datum. Zitate von Marek wörtlich.
- Zahlen immer mit Datum („Stand 23.10.2026“), weil sie altern.
- Das Repo soll öffentlich werden. FIN, IP-Adressen, Hostnamen aus dem Heimnetz,
  Reifensensor-IDs, Kilometerstände und Passwörter bleiben draußen; Beispiele sagen
  „ein mDNS-Name (*.local)“ oder „die Adresse des OVMS im lokalen Netz“.
- Die interne Haftungsabwägung (`docs/haftung/`, nur lokal) wird nur als vorhanden erwähnt.

## Übersicht

| Nr. | Entscheidung | Status | Datum |
|---|---|---|---|
| [0001](0001-ovms-als-diagnoseschnittstelle.md) | Das OVMS im Auto ist die Diagnoseschnittstelle der App | Angenommen | 13.08.2026, Löschen am Auto bestätigt 26.09.2026 |
| [0002](0002-ssh-transport-mit-sshpass.md) | Transport über System-ssh mit sshpass, das Passwort geht nur über die Umgebung | Angenommen | 13.08.2026, Passwort über `SSHPASS` 26.09.2026 |
| [0003](0003-eine-ssh-sitzung-je-vorgang.md) | Eine SSH-Sitzung je Vorgang und eine OVMS-Abfrage zur Zeit | Angenommen | 26.09.2026 |
| [0004](0004-kein-script-eval-mit-ausgabe.md) | `script eval` über SSH nur ohne Befehlsausgabe, der KWP-Mitschnitt bleibt abgeschaltet | Angenommen | 26.09.2026 |
| [0005](0005-nur-lesen-ab-werk-und-loeschschutz.md) | Die App liest ab Werk nur, Löschen braucht Freischaltung, Stillstand und Befund | Angenommen | 20.08.2026, Löschschutz 26.09.2026 |
| [0006](0006-sicherheitsrelevante-module-und-airbag.md) | Sicherheitsrelevante Steuergeräte nur einzeln mit zweiter Rückfrage, Airbag nur lesend | Angenommen | 26.09.2026 |
| [0007](0007-nur-bestaetigte-fehler-auslesen.md) | „Fehler auslesen“ fragt bei UDS-Steuergeräten nur bestätigte Fehler ab | Angenommen | 13.08.2026 |
| [0008](0008-klartexte-je-steuergeraet.md) | Klartexte gelten je Steuergerät und stehen in eigenen Worten in JSON-Tabellen | Angenommen | 26.09.2026, Klartext-Strategie 13.08.2026 |
| [0009](0009-rust-kern-tauri-sveltekit.md) | Die Logik liegt in einem Rust-Kern ohne GUI-Abhängigkeiten, Tauri 2 und SvelteKit bilden Hülle und Oberfläche | Angenommen | 13.08.2026, Testaufbau 26.09.2026 |
| [0010](0010-reifendruck-ueber-ovms-plugin.md) | Den Reifendruck führt das Plugin `tpms451.js`, „aktuell“ zeigt die App nur bei eingeschalteter Zündung und gültigem Frame | Angenommen | 26.09.2026 |
| [0011](0011-zellwerte-aus-ovms-metriken.md) | Die Zellwerte des HV-Akkus liest die App aus den Metriken, die das OVMS vorhält | Angenommen | 23.10.2026 |
| [0012](0012-fahrzeugdaten-bleiben-privat.md) | Fahrzeug- und Zugangsdaten bleiben lokal, ins Repo kommen nur geprüfte Auszüge | Angenommen | 09.08.2026, Zugangsdaten 13.08.2026, Regeln für Code und Tests 26.09.2026, Nachtrag 23.10.2026 |
| [0013](0013-lizenz-gpl-und-nicht-kommerziell.md) | Sternwarte-451 steht unter GPL-3.0-or-later und ist ein privates, nicht kommerzielles Projekt | Angenommen | 09.08.2026, Lizenztext und Herkunft 26.09.2026 |
| [0014](0014-keine-entwarnung-ohne-antwort.md) | Entwarnung gibt die Oberfläche nur für Module, die geantwortet haben | Angenommen | 23.10.2026 |
| [0015](0015-ovms-ueber-mdns-namen.md) | Die App erreicht das OVMS über seinen mDNS-Namen, das System muss `.local` auflösen | Angenommen | 23.10.2026 |
| [0016](0016-ladeprotokoll-ueber-ovms-plugin.md) | Ladevorgänge zeichnet das Plugin `ladelog451.js` auf der SD-Karte des OVMS auf, die App holt sie auf Knopfdruck | Angenommen | 05.12.2026 |

0001 bis 0015 sind am 23.10.2026 nachgetragen, aus Commits, Specs, Plänen und
Arbeitsnotizen. Alternativen stehen dort nur, wo sie damals belegbar erwogen wurden.
0014 und 0015 stammen aus der Fehlersuche vom 23.10.2026; Marek hat beide am selben Abend
angenommen.
