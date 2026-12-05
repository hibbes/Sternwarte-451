# Backlog Sternwarte-451

Offene Aufgaben, grob nach Priorität. Erledigtes wandert mit Datum nach unten oder wird gelöscht.

## Funktionen

### Airbag-Fehlerspeicher löschen (gewünscht 26.09.2026)
Stand: Die App führt das Airbag-Steuergerät (0x7A4/0x7A5, KWP2000, sehr wahrscheinlich N2/7,
A 451 901 25 01) bewusst **nur lesend**.

Technisch ist Löschen sehr wahrscheinlich möglich: gleicher KWP-Weg wie bei RDKS und Klima
(`10 92`, dann `14 FF 00`). Handtester wie iCarsoft und Foxwell löschen Airbag-Fehler am 451 laut
Forenberichten ohne Security Access. Crash-Daten lassen sich per Diagnose nicht löschen.

Umsetzung, wenn gewünscht:
- eigene Freischaltung in den Einstellungen ("Airbag-Löschen erlauben"), standardmäßig aus,
  springt nicht dauerhaft an
- zusätzlich zu CAN-Write und den zwei Rückfragen eine **dritte Rückfrage** mit Airbag-spezifischem Text
  (Ursache klären, Stecker unter den Sitzen, Wickelfeder, Gurtstraffer; ein aktiver Fehler kommt
  sofort wieder; Störung kann auch die Hochvolt-Crashabschaltung betreffen)
- Backend-Sperre bleibt, nur mit eigenem Parameter (analog `confirm_safety`)
- "Alle Fehler löschen" überspringt den Airbag weiterhin
- Befund vor dem Löschen sichern, Stillstandsprüfung wie bei allen Modulen
- vorher einmal am Auto mit einem tatsächlich gespeicherten Airbag-Fehler den Ablauf mitschneiden
- README-Abschnitt "Haftung und Sicherheit" und Starthinweis anpassen (Version erhöhen)

### Fehlerspeicher: einmal aufgetretene Fehler zeigen (Anlass 23.10.2026)
`read_all` fragt nur bestätigte Fehler (`19 02 08`). Ein einmaliges Ereignis, das noch nicht bestätigt
ist, bleibt so unsichtbar (Status 0x20 "seit dem Löschen fehlgeschlagen", 0x04 "vorläufig"). Anlass:
Der smart fuhr am 23.10. nicht los, die App fand keinen Fehler. Vorschlag: zusätzlich `19 02 2C`
abfragen und diese Einträge getrennt als "einmal aufgetreten" zeigen (Statusmaske des Moduls beachten,
CSHV unterstützt 0x20 nicht). Dabei prüfen, ob die App "keine Antwort" (Bus schläft) deutlich von
"0 Fehler" trennt.

### Ladeprotokoll: Ladekurve, Leistung, Zellverhalten (gewünscht 05.12.2026)
Spec `docs/superpowers/specs/2026-12-05-ladeprotokoll-design.md`, ADR 0016 (Angenommen),
Plan `docs/superpowers/plans/2026-12-05-ladeprotokoll.md`, Branch `feat/ladeprotokoll`.
Plugin `ladelog451.js` schreibt je Ladevorgang eine CSV auf die SD-Karte, Karte „Ladevorgänge“ holt sie
auf Knopfdruck und räumt die SD-Karte danach auf. Entscheidungen vom 05.12.2026 in der Spec.
Plugin läuft seit 05.12.2026 auf dem Modul (1.1). App-Teil seit 05.12.2026 in `main`, am selben Abend
am Auto erprobt: Holen und Aufräumen funktionieren (Nachtrag in ADR 0016). **Offen:** Beim Laden ohne Zündung antwortet das BMS nicht (Zellwerte veraltet,
`getvolts` mit Zeitüberschreitung, `poller status` Ticker 9999). Prüfen: Zündung an während des
Ladens, dann `metrics list -s v.b.c.voltage`; Poller-Verhalten der Firmware 3.3.006.
**Offen beim nächsten Laden** (Plan Task 9): Holen während der Ladung, Meldung „aufgeräumt“ nach dem
Laden ansehen (bestätigt den Antworttext des Moduls auf `vfs rm`, "VFS File deleted" aus dem
Firmware-Quelltext), `m.monotonic` vergleichen, BMS-Antwort bei eingeschalteter Zündung während des Ladens.

### Weitere
- **Live-Test des neuen Löschablaufs** am stehenden Auto (Zündung an): erst ein Modul, dann
  "Alle Fehler löschen"; prüfen, ob die OVMS-Konsole `metrics list v.p.speed` rechtzeitig ausgibt
  und 21 obdii-Zeilen in einer Sitzung sauber abarbeitet. Danach `feat/rdks` nach `main` übernehmen.
- **Doppelklick-Sperre** der zweiten Löschrückfrage unter WebKitGTK (Tauri) prüfen, bisher nur in Chrome getestet.
- **Löschen bei SAM, ESP und Lenkung** einmal live bestätigen (bisher nur RDKS, Klima und die UDS-Geräte).
- **Experimenteller KWP-Mitschnitt** (Zeitangaben der KWP-Geräte) sicher neu bauen: Konsolenzeilen statt
  `script eval` mit Exec-Ausgabe (löste einen Watchdog-Neustart des OVMS aus), dann am Auto testen und
  wieder freischalten.
- **`xse canwrite`**: am Modul prüfen und dokumentieren, ob die App diese OVMS-Einstellung wirklich braucht;
  ggf. in den Starthinweis aufnehmen.
- **Airbag-Zuordnung** von 0x7A4 endgültig bestätigen (Etikett am Steuergerät oder Werkstatt-Tester mit
  OVMS-Mitschnitt über Y-Kabel).

## Beobachten
- Kehren die RDKS-Fehler D164/D165 (Reifendrucksensoren hinten) nach dem Löschen am 26.09.2026 wieder,
  sind die hinteren Sensoren fällig (vermutlich Batterien der rund 12 Jahre alten Schrader-Sensoren).
- Alte Fehler, die am 26.09.2026 gelöscht wurden (Ladegerät, Telematik, Crash-Hochvoltabschaltung, Klima):
  nach ein bis zwei Wochen neu auslesen, was wiederkommt, ist echt.

## Vor einer Veröffentlichung
Stand 05.12.2026, Zweig `release/oeffentlich`:
- **Erledigt:** erfundene Sensor-IDs in allen Testdaten; Satz zum Mercedes-Stern gestrichen; lokale
  Pfade und interne Hostnamen aus Plänen und Specs; Abschnitt „Was du brauchst“ im README.
- **Historie:** wird nicht umgeschrieben. Das öffentliche Repo beginnt mit einem Startcommit aus dem
  bereinigten Stand unter der GitHub-noreply-Adresse; dieses Repo bleibt privat.
- **Nach der Freigabe** (Marek, 05.12.2026): nur noch im öffentlichen Repo weiterarbeiten, das private bleibt als
  Archiv. Der Startcommit wird unmittelbar vor dem Anlegen aus dem neuesten Stand von `release/oeffentlich` gebaut;
  offene Zweige vorher dort hineinführen.
- **Entschieden 05.12.2026 (Marek):** smart-Zeichnung neu nach eigenem Foto gezeichnet und abgenommen (erledigt, 4545fd0);
  Vorname in ADRs und Kommentaren bleibt; Repo-Name: das private wird zu `Sternwarte-451-privat`, das
  öffentliche bekommt `Sternwarte-451`. Impressum mit Wohnanschrift im README (§ 18 Abs. 1 MStV).
  Freigabe zum Veröffentlichen erteilt (05.12.2026).
- **Offen, optional:** anwaltliche Durchsicht der Haftungstexte.

## Erledigt

### Dashboard, ehrliche Verbindungsanzeige, Kippschalter (gewünscht und erledigt 23.10.2026)
Dashboard unter der Sprechblase mit Ladestand (Anzeige und echt), SOH und Gesamtkilometer
(`app/src/lib/components/Dashboard.svelte`, Befehl `vehicle_status`, `app/core/src/status.rs`): eine
SSH-Sitzung mit sechs `metrics list`-Zeilen, kein CAN-Senden. Der Verbindungstest liest dieselbe
Sitzung statt `3E00` an das BMS zu senden; beim Start liefert sie Verbindungszustand und Dashboard.
"Alle Fehler löschen" steht im Dashboard, jede löschbare Karte mit Fehlern (außer dem Airbag) zeigt
bei Nur-Lesen den Hinweis auf den Schalter, und Nur-Lesen / CAN-Write ist ein Kippschalter.

Anlass war der Vorfall vom 23.10.2026: Der Host war nicht auflösbar, jede SSH-Sitzung scheiterte, und
trotzdem standen "Alles sauber, kein Eintrag." und "verbunden" da. Jetzt sagt die Sprechblase "Ich
erreiche das OVMS nicht." oder nennt die Steuergeräte ohne Antwort. Die Leiste zeigt "verbunden" nur,
solange die jüngste Sitzung eine Antwort brachte, und Leiste, Einstellungsdialog und Dashboard nennen
den Grund (Name nicht auflösbar, keine Antwort im Netz, Gerät lehnt SSH ab, Anmeldung abgelehnt,
Zeitüberschreitung, ssh oder sshpass fehlt). Unter Linux brauchen `.local`-Namen nss-mdns (Avahi). Der
Host hat keine Voreinstellung mehr.

### Zellspannungen des HV-Akkus anzeigen (gewünscht und erledigt 23.10.2026)
Knopf "HV-Akku" und Karte "Hochvoltakku" (`app/core/src/cells.rs`, Befehl `cell_values`,
`app/src/lib/components/CellCard.svelte`). Eine SSH-Sitzung mit `metrics list v.b.` (liefert auch
alle `xse.v.b.*`), `v.e.on`, `v.c.charging` und `m.monotonic`, kein CAN-Senden. `metrics list xse`
fragt die App nie ab, weil dort unter `xse.mybms.batt.vin` die FIN steht. Die Karte zeigt Ladestand,
SOH, Spreizung der Zellspannungen, Temperatur, mittlere Kapazität und Alter der letzten
Kapazitätsmessung, dazu Balken je Zelle für Spannung und Kapazität, die auffälligen Zellen (Warnstufe
aus `.alert` und die drei schwächsten nach Kapazität), die neun Temperaturfühler und eine Tabelle
aller Zellen.

Geklärt: min und max je Zelle und je Fühler, größte Abweichung und Warnstufe setzt die Firmware nur
beim Neustart des OVMS, mit `bms reset` oder über die OVMS-Weboberfläche zurück (`vehicle_bms.cpp`).
Die kleinste Kapazität je Zelle (`xse.v.b.c.capacity.min`) setzt nur der Neustart zurück: `bms reset`
und die Weboberfläche rufen `OvmsVehicle::BmsResetCellStats` auf, die nicht virtuell ist und die
Kapazitäten aus `ed_can_poll.cpp` nicht kennt. Die Karte nennt deshalb die Zeit seit dem Start des
OVMS (`m.monotonic`) als längstmögliche Spanne. `v.b.p.voltage.min/max` und `v.b.p.temp.min/max`
sind dagegen Werte der letzten Messung; die Karte beschriftet sie so. Die Kapazität je Zelle meldet
das OVMS in As/10, also Ah = Rohwert / 360.

Vergleichswerte vom 23.10.2026: Bei schlafendem Auto (Kapazitätsmessung 6 Tage alt) war Zelle 63
die schwächste (Rohwert 16191, also 45,0 Ah, 3,7 % unter dem Mittel), danach 62 und 93, SOH 86,5 %.
Mit Zündung an (Messung vom selben Tag) lag Zelle 63 bei 49,5 Ah (1,1 % unter dem Mittel), SOH
95,1 %. Danach folgen sechs Zellen mit gleicher Kapazität (42, 47, 62, 75, 82, 84); die App zeigt
davon die beiden mit der kleinsten Kapazität seit dem Neustart (`xse.v.b.c.capacity.min`), 62 und
75, und nennt den Gleichstand in Liste, Tooltip und Legende. Zelle 63 trägt die OVMS-Warnstufe 1,
größte Abweichung -43 mV.
