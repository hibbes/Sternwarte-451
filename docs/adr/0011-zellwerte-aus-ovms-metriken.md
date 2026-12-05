# ADR 0011: Die Zellwerte des HV-Akkus liest die App aus den Metriken, die das OVMS vorhält

- **Status:** Angenommen
- **Datum:** 23.10.2026
- **Entschieden von:** Marek (Wunsch vom 23.10.2026, wörtlich in der Spezifikation; Weg über die
  Metriken im Backlog 1537e07; Haftungstexte zu den Akkuwerten laut f4db5c2 von Marek
  freigegeben). Eine Freigabe des Baus selbst ist nicht festgehalten.
- **Belege:** 1537e07 (`BACKLOG.md`, Punkt „Zellspannungen des HV-Akkus anzeigen“); Spezifikation
  „Zellwerte des Hochvoltakkus in der Sternwarte 451ED“ vom 23.10.2026 (Arbeitsstand der Sitzung,
  nicht im Repo); `doc/uds_451.md` (BMS, DID 0x0208, 0x0310, 0xF190); Vorbild
  `app/core/src/ovms.rs` (`TYRE_COMMANDS`, `tyres_with()`); Umsetzung f4db5c2 (23.10.2026):
  `app/core/src/cells.rs`, `app/core/src/ovms.rs` (`CELL_COMMANDS`, `cell_values()`,
  `cells_with()`, Test `cell_commands_never_reach_the_vin`), Tauri-Befehl `cell_values`,
  `app/src/lib/cells.ts`, `app/src/lib/components/CellCard.svelte`, Testdaten
  `app/core/testdata/ovms_cells_awake_session.txt` und `ovms_cells_asleep_session.txt`,
  `BACKLOG.md` (Abschnitt „Erledigt“); Arbeitsnotizen vom 08.08. und 23.10.2026 (lokal)

## Kontext

Marek am 23.10.2026: „Wäre toll, man könnte in der Sternwarte auch die Zellspannungen des
HV-Packs sehen.“ Am selben Tag waren die Akkuwerte wegen eines Startproblems von Hand an der
OVMS-Konsole gelesen worden (Arbeitsnotiz). Zwei Wege führen an die Werte:

- **Diagnose am BMS** (0x7E7/0x7EF): Zellspannungen über `22 02 08`, mit ADC-Korrektur aus
  `22 02 07`, Kapazitäten über `22 03 10`; die Firmware kennt dafür auch
  `xse obd request getvolts` (`doc/uds_451.md`). Dieselbe Tabelle führt unter `F1 90` die
  Batterie-FIN.
- **Metriken des OVMS:** Das smart-ED-Fahrzeugmodul fragt das BMS bei wachem Auto (Zündung an
  oder Laden) selbst ab und hält die Ergebnisse vor: `v.b.c.voltage` (93 Zellen) mit `.min`,
  `.max`, `.dev.max` und `.alert`, `v.b.c.temp` (9 Fühler), `xse.v.b.c.capacity` (Kapazität je
  Zelle) und Kennzahlen des Packs. Schläft das Auto, bleibt der letzte Stand stehen
  (Spezifikation, geprüft am Quelltext der Firmware 3.3.006, `ed_can_poll.cpp`,
  `vehicle_bms.cpp`).

Im Namensraum `xse` steht unter `xse.mybms.batt.vin` die FIN des Fahrzeugs (Arbeitsnotiz
08.08.2026, `BACKLOG.md`). Laut Spezifikation darf die FIN nie in Code, Tests, Befunde,
Oberfläche oder Repo gelangen.

## Entscheidung

1. **Eine Sitzung, nur Metriken.** `cell_values` schickt in einer SSH-Sitzung genau
   `metrics list v.b.`, `metrics list v.e.on`, `metrics list v.c.charging` und
   `metrics list m.monotonic` (`CELL_COMMANDS`, [ADR 0003](0003-eine-ssh-sitzung-je-vorgang.md)).
   `metrics list` filtert per Teilstring, `v.b.` liefert also auch alle `xse.v.b.*`. Die App
   sendet dabei nichts auf den CAN-Bus.
2. **Die FIN bleibt draußen.** `metrics list xse` und jede Abfrage mit `mybms` sind
   ausgeschlossen. Ein Test prüft die Befehlsliste auf `xse` ohne `.v.b.`, `mybms` und `vin`, ein
   zweiter, dass eine eingeschobene FIN-Zeile nirgends im serialisierten Ergebnis landet. Der
   Parser verwirft unbekannte Zeilen und gibt die Rohausgabe nie weiter
   ([ADR 0012](0012-fahrzeugdaten-bleiben-privat.md)).
3. **Frische offen ausweisen.** `live` ist wahr, wenn `v.e.on`, `v.c.charging` oder
   `xse.v.b.hv.active` `yes` meldet, falsch, wenn alle vorhandenen `no` melden, sonst unbekannt.
   Die Karte zeigt „aktuell“, „letzter Stand, Auto schläft“ oder „Frische unbekannt“. Min, Max,
   größte Abweichung und Warnstufe setzt die Firmware nur beim Neustart des OVMS, mit
   `bms reset` oder über die Weboberfläche zurück. Die kleinste Kapazität je Zelle
   (`xse.v.b.c.capacity.min`) setzt nur der Neustart zurück (`BACKLOG.md`, f4db5c2). Die Karte
   nennt deshalb die Zeit seit dem Start des OVMS (`m.monotonic`) als längstmögliche Spanne.
4. **Deutung aus dem Quelltext.** Die Kapazität je Zelle kommt in As/10, also Ah = Rohwert / 360.
   SOH berechnet das OVMS aus der schwächsten Zelle bezogen auf 52 Ah; die Karte nennt ihn eine
   Schätzung.
5. **Oberfläche.** Knopf „HV-Akku“ neben „Reifendruck“, gesperrt wie alle OVMS-Knöpfe; Karte
   „Hochvoltakku“ mit Kennzahlen, Balken je Zelle für Spannung oder Kapazität, auffälligen Zellen
   und den neun Temperaturfühlern. Die Fußzeile steht immer, auch ohne Antwort: „Die Werte meldet
   das Batteriesteuergerät über das OVMS. Sie ersetzen keine Prüfung des Akkus in einer
   Fachwerkstatt mit Hochvolt-Qualifikation.“ Das folgt dem Hinweis der Reifendruck-Karte
   ([ADR 0010](0010-reifendruck-ueber-ovms-plugin.md)).

## Konsequenzen

**Gewinn:** Die Karte erzeugt keinen Diagnoseverkehr auf dem Bus und zeigt auch bei schlafendem
Auto den letzten Stand, als solchen gekennzeichnet. Tests sichern Befehlsliste und Ergebnis gegen
die FIN ab; echte Sitzungen vom 23.10.2026 bei Zündung an und bei schlafendem Bus dienen als
Testdaten ([ADR 0009](0009-rust-kern-tauri-sveltekit.md)).

**Kosten und Risiken:**

- Die App übernimmt Abfrage und Deutung des Fahrzeugmoduls. SOH schwankt mit jeder
  Kapazitätsmessung des BMS: am 23.10.2026 binnen 10 Minuten 86,5 % und 95,1 % (Spezifikation).
- Ein Zurücksetzen der Statistik von Hand ist nicht erkennbar; die genannte Spanne ist eine
  Obergrenze.
- Die Karte kennt den Zeitpunkt der Spannungsmessung nicht, nur das Alter der letzten
  Kapazitätsmessung (`xse.v.b.p.last.meas.days`).
- Der Schutz der FIN hängt an Befehlsliste und Parser. Legt eine künftige Firmware weitere Daten
  unter `v.b.` ab, kommen sie mit in die Sitzung; der Parser verwirft sie, solange er sie nicht
  kennt.
- Umgesetzt mit f4db5c2; ein Live-Test der Karte ist nicht festgehalten (Stand 23.10.2026).

## Erwogene Alternativen

- **Eigene UDS-Abfrage `22 02 08` am BMS** (`doc/uds_451.md`; in der Arbeitsnotiz zu
  Sternwarte-451 vom August als erste UDS-Abfrage vorgemerkt): verworfen. Sie wäre eine Botschaft
  auf dem Bus, bräuchte ein waches Auto und eine eigene Dekodierung samt ADC-Korrektur, während
  das OVMS dieselben Werte schon vorhält. Backlog (1537e07) und Spezifikation begründen die Wahl
  mit „kein CAN-Senden“; eine ausführlichere Abwägung ist nicht festgehalten.
- **`metrics list xse`:** hätte alle Zusatzmetriken in einem Befehl geliefert und enthält die FIN;
  ausgeschlossen (Backlog, Spezifikation).

## Neu prüfen, wenn

- eine neue Firmware Namen, Einheiten oder Inhalt der Metriken unter `v.b.` ändert,
- der Live-Test zeigt, dass die Metriken bei wachem Auto zu selten erneuert werden,
- die App einen Verlauf der Zellwerte speichern soll.
