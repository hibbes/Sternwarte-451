# Design-Spec: Ladeprotokoll (Ladekurve, Leistung, Zellverhalten)

- Datum: 2026-12-05
- Status: Freigegeben (Marek, 05.12.2026, Entscheidungen am Ende)
- Teil von: Sternwarte-451
- Baut auf: [ADR 0011](../../adr/0011-zellwerte-aus-ovms-metriken.md) (Zellwerte aus Metriken),
  [ADR 0010](../../adr/0010-reifendruck-ueber-ovms-plugin.md) (Plugin auf dem Modul),
  [ADR 0003](../../adr/0003-eine-ssh-sitzung-je-vorgang.md), [ADR 0004](../../adr/0004-kein-script-eval-mit-ausgabe.md),
  [ADR 0012](../../adr/0012-fahrzeugdaten-bleiben-privat.md)
- Entscheidung dazu: [ADR 0016](../../adr/0016-ladeprotokoll-ueber-ovms-plugin.md) (Angenommen)
- Bauplan: [`2026-12-05-ladeprotokoll.md`](../plans/2026-12-05-ladeprotokoll.md)

## Ziel

Marek am 05.12.2026: „Kann man für die Sternwarte etwas STatistik für den Ladevorgang
herausholen? Ladekurve? Leistung? Zellverhalten?“

Die App soll für jeden Ladevorgang zeigen, wie viel Leistung und Energie der Akku aufgenommen
hat, wie sich die 93 Zellen dabei verhalten und wie warm Akku, Ladegerät und Ladesteckdose
wurden. Über mehrere Ladevorgänge hinweg soll sichtbar werden, ob die schwachen Zellen
(Stand 05.12.2026: 62, 63, 93) weiter abfallen. Die Kapazitätsschätzung des BMS (SOH) schwankt
dafür zu stark (Arbeitsnotiz 23.10.2026: am selben Tag 86,5 % und 95,1 %).

## Was das OVMS beim Laden liefert (Stand 05.12.2026, Firmware 3.3.006)

Geprüft am Quelltext des smart-ED-Moduls (`vehicle_smarted.cpp`, `ed_can_poll.cpp`) und live
während eines Ladevorgangs an einer Haushaltssteckdose (rund 2,1 kW am Akku).

**Verlässlich (Akkuseite):**

| Metrik | Inhalt | Quelle, Takt beim Laden |
|---|---|---|
| `v.b.voltage`, `v.b.current`, `v.b.power` | Spannung, Strom, Leistung am Akku; Laden hat negative Leistung | CAN 0x448/0x508, laufend |
| `v.b.soc`, `xse.v.b.real.soc` | angezeigter und echter Ladestand | laufend |
| `v.c.kwh` | Energie in den Akku seit Ladebeginn, aus Spannung mal Strom alle 10 s | `HandleCharging()` |
| `v.b.c.voltage` | 93 Zellspannungen | BMS 22 02 08, alle 60 s (`xse.cell_interval_chg`, Standard 60) |
| `v.b.c.temp` | 9 Temperaturfühler | BMS 22 02 01, alle 120 s |
| `xse.v.nlg6.temp.coolingplate`, `.temp.socket`, `.temps` | Ladegerät: Kühlplatte, Ladesteckdose, Einzelfühler | NLG6 22 02 23, alle 60 s |
| `xse.v.nlg6.dc.hv` | Ausgangsspannung des Ladegeräts | NLG6 22 02 26, alle 3 s |
| `v.c.state`, `v.c.charging`, `v.c.pilot` | Ladezustand | laufend |
| `m.time.utc` | Uhrzeit des Moduls | System |

**Nachtrag 05.12.2026, 12:00 (erste Aufzeichnung):** Die Tabelle stimmt für den Bus, aber nicht für
die Werte, die das Modul per Diagnose abfragt. Während dieses Ladevorgangs ohne Zündung waren
`v.b.c.voltage`, `v.b.c.temp`, `xse.v.b.c.capacity` und alle `xse.v.nlg6.*` veraltet
(`metrics list -s`: `[99S]`), eine Einzelanfrage `xse obd request getvolts` (BMS 22 02 08) endete mit
„timeout waiting for response“, `poller status` zeigte Zustand 3 mit dem Ticker im Startwert 9999.
Frisch (`[00-]`) waren nur die Werte vom Bus: Ladestand, echter Ladestand, Spannung, Strom,
Leistung, kWh. Ladekurve und Leistung lassen sich so aufzeichnen, das Zellverhalten beim Laden
derzeit nicht. Das Plugin schreibt deshalb seit Version 1.1 veraltete Messwerte nicht mehr
(Commit 2e6c247). Offen: ob das BMS mit eingeschalteter Zündung während des Ladens antwortet und
warum der Poller nicht weiterzählt.

**Unbrauchbar (Netzseite):** `v.c.voltage` stand auf 0 V, `xse.v.nlg6.main.volts` und
`.main.amps` auf 0. `v.c.power` und `v.c.current` hingen von 11:00 bis mindestens 11:30 auf
1,27 kW und 5,4 A, während der Akku 2,09 kW aufnahm. `v.c.efficiency` sprang zwischen 20 und
70 %. Die Werte entstehen in `PollReply_NLG6_ChargerAmps()` nur, wenn das Ladegerät einen
Netzstrom ungleich 0 meldet, sonst bleibt der alte Wert stehen. Ein Wirkungsgrad lässt sich
damit nicht berechnen.

## Umfang

1. **Plugin `ladelog451.js` auf dem OVMS** zeichnet jeden Ladevorgang in einer Datei auf der
   SD-Karte auf, auch nachts per Timer, ohne dass die App läuft.
2. **Karte „Ladevorgänge“ in der App** holt neue Dateien auf Knopfdruck in einer SSH-Sitzung,
   speichert sie lokal und zeigt Liste, Einzelansicht und Verlauf über mehrere Ladevorgänge.

## Nicht-Umfang

- Netzseite, Wirkungsgrad und Ladeverluste (Daten fehlen, siehe oben). Ein eigener Zähler an
  der Ladestelle wäre eine spätere Erweiterung.
- Live-Anzeige während des Ladens (bräuchte dauerndes Abfragen, [ADR 0003](../../adr/0003-eine-ssh-sitzung-je-vorgang.md)).
- Jede Steuerung des Ladens (Ladestrom, Ladeende, Timer). Das Plugin sendet nichts auf den Bus.
- Fahrten, Verbrauch, Position, Kilometerstand.
- Hochladen auf einen Server.

## 1. Plugin `ladelog451.js`

**Ablage und Start** wie `tpms451.js`: `/store/scripts/lib/ladelog451.js`, `require` in
`ovmsmain.js`, danach `script reload`. Die Datei liegt im Repo unter `ovms-plugin/`.

**Takt:** `PubSub.subscribe('ticker.60', …)`. Jede Minute prüft das Plugin `v.c.charging`.

- Ein Ladevorgang beginnt mit dem ersten Tick, an dem `v.c.charging` `yes` meldet. Das Plugin
  legt dann eine neue Datei an.
- Er endet, wenn `v.c.charging` an zwei Ticks hintereinander `no` meldet oder `v.c.pilot` `no`
  wird. Das Plugin schreibt dann eine Schlusszeile mit dem letzten `v.c.state` und schließt die
  Datei.
- Startet das OVMS während eines Ladevorgangs neu, beginnt eine neue Datei. Die App erkennt
  zusammengehörige Dateien am Zeitabstand (offene Frage 5).

**Lesen nur über `OvmsMetrics`:** `OvmsMetrics.GetValues([...])` mit einer festen Namensliste.
Kein `OvmsCommand.Exec`, kein `metrics set`, kein CAN-Senden, keine Benachrichtigung. Damit
greift die Falle aus [ADR 0004](../../adr/0004-kein-script-eval-mit-ausgabe.md) nicht, und das Plugin
ändert nichts am Fahrzeug.

**Dateiformat:** CSV mit Satzart in der ersten Spalte, eine Datei je Ladevorgang:
`/sd/usr/sternwarte/ladung/JJJJMMTT-HHMM.csv` (UTC-Startzeit).

| Satzart | Wann | Felder |
|---|---|---|
| `K` | einmal am Anfang | Formatversion, Plugin-Version, `v.c.type`, `v.c.mode`, `xse.v.nlg6.amps.setpoint` |
| `M` | jede Minute | Zeit (UTC, Sekunden), `v.b.soc`, `xse.v.b.real.soc`, `v.b.voltage`, `v.b.current`, `v.b.power`, `v.c.kwh`, Zellspannung min/max/Mittel/Streuung, Zelle mit min/max, Akkutemperatur min/max, Ladegerät Kühlplatte/Steckdose, `xse.v.nlg6.dc.hv`, `v.b.12v.voltage`, `v.c.state` |
| `Z` | alle 10 Minuten, am Schluss, und jede Minute ab 90 % angezeigtem Ladestand | Zeit, 93 Zellspannungen in mV, 9 Temperaturen in 0,1 °C |
| `E` | am Ende | Zeit, letzter `v.c.state`, Grund (`charging_no`, `pilot_off`) |

Die Zellstatistik der `M`-Zeile rechnet das Plugin selbst aus `v.b.c.voltage`, damit Statistik
und `Z`-Zeile aus demselben Stand stammen. Die Werte `v.b.c.voltage.min`, `.max` und `.dev.max`
der Firmware taugen dafür nicht, sie gelten seit dem letzten Neustart des Moduls.

**Größe:** etwa 150 Byte je `M`-Zeile und 550 Byte je `Z`-Zeile. Ein Ladevorgang von 10 auf
100 % an der Haushaltssteckdose (rund 8 Stunden) ergibt grob 480 `M`- und 80 `Z`-Zeilen, also
etwa 120 KB. Bei zwei Ladevorgängen je Woche sind das rund 12 MB im Jahr.

**Schreiben:** Das Plugin sammelt die Zeilen im Speicher und hängt sie alle 10 Minuten und am
Ende mit `VFS.Save({ path, data, append: true })` an. Die OVMS-Doku (`scripting.rst`, Abschnitt
VFS) warnt, dass Schreiben das Modul kurz anhalten kann und während Fahrt oder Laden möglichst
unterbleiben soll. Seltenes Schreiben kleiner Blöcke ist der Kompromiss (offene Frage 2).

**SD-Karte fehlt oder ist nicht eingehängt:** `VFS.Save` meldet `volume not mounted`. Das
Plugin behält dann bis zu 64 KB im Speicher, versucht es beim nächsten Schreibtakt wieder und
verwirft danach zuerst die ältesten `Z`-Zeilen. Eine Zeile `L` (verloren, Anzahl) markiert die
Lücke.

**Löschen:** Das Plugin löscht keine Dateien. Aufgeräumt wird von der App (Abschnitt 2).

**Kopfkommentar** nach dem Muster von `tpms451.js`: Zweck, Satzarten, Installation, Hinweis,
dass die Netzseite fehlt, und Diagnose nur im Web-Editor.

## 2. App

**Rust-Kern, neues Modul `app/core/src/charge.rs`:**

- `parse_session(text) -> ChargeSession`: liest eine Datei, prüft die Formatversion, toleriert
  eine abgeschnittene letzte Zeile (Ladevorgang läuft noch) und markiert Lücken über 3 Minuten.
- `session_summary()`: Beginn, Dauer, Ladestand am Anfang und am Ende (angezeigt und echt), Energie in den
  Akku (`v.c.kwh` am Ende), mittlere und höchste Leistung, Zellspanne am Anfang, bei 50 % und am
  Ende, schwächste Zellen, höchste Temperatur von Akku, Ladegerät und Steckdose.
- `cell_trend(sessions)`: je Zelle die Abweichung vom Mittel bei gleichem angezeigtem Ladestand
  (Vorschlag: 80 %) über alle Ladevorgänge.

**OVMS-Zugriff in `app/core/src/ovms.rs`:** Knopf „Ladevorgänge holen“ startet EINE gestaffelte
Sitzung über `run_staged()` (wie beim Löschen): Stufe 1 `vfs ls /sd/usr/sternwarte/ladung/`,
Stufe 2 nach dieser Liste `vfs rm` für aufgeräumte und `vfs cat` für neue Dateien. Höchstens fünf
Dateien je Knopfdruck, der Rest beim nächsten. Ob `vfs cat` 120 KB über SSH zügig liefert, ist
am Modul zu prüfen.

**Aufräumen auf der SD-Karte (Entscheidung 05.12.2026):** Die App löscht eine Datei auf der
SD-Karte erst beim nächsten Holen nach dem Speichern, und nur wenn alle drei Bedingungen
gelten: Die lokale Kopie liegt im App-Datenverzeichnis, die Datei ist abgeschlossen, und ihre
Größe passt zur Größe, die `vfs ls` zeigt. Abgeschlossen heißt: Sie endet mit einer `E`-Zeile,
oder `vfs ls` zeigt eine jüngere Ladedatei (Ergänzung 05.12.2026, siehe unten). Die jüngste Datei
ohne `E`-Zeile bleibt immer stehen, denn in sie kann das Plugin noch schreiben. Danach ist die
lokale Kopie die einzige.

*Ergänzung 05.12.2026:* Ein `script reload` oder Neustart des Moduls mitten im Laden beendet eine
Datei ohne `E`-Zeile, das Plugin beginnt eine neue (erste Erprobung: `20261205-1051.csv` und
`20261205-1113.csv`). In eine ältere Datei schreibt das Plugin danach nicht mehr, weil jeder
Ladevorgang eine neue Datei mit eigener Startzeit anlegt. Marek: „Ja, die App soll sie löschen
dürfen“. Das ist ein
Schreibzugriff auf die SD-Karte des Moduls, keiner aufs Fahrzeug; der Löschschutz aus
[ADR 0005](../../adr/0005-nur-lesen-ab-werk-und-loeschschutz.md) betrifft Fehlerspeicher und bleibt
unberührt. Die Karte nennt, wie viele Dateien aufgeräumt wurden.

**Ablage:** im App-Datenverzeichnis unter `ladung/`, wie die Befunde unter `befunde/`
([ADR 0012](../../adr/0012-fahrzeugdaten-bleiben-privat.md)). Ins Repo kommen nur erfundene oder
geprüfte Auszüge als Testdaten.

**Oberfläche, neue Karte `ChargeCard.svelte`:**

- Liste: Datum, Dauer, Ladestand am Anfang und am Ende, kWh, höchste Leistung, Zellspanne am Ende.
- Einzelansicht: Leistung und Ladestand über die Zeit; Zellspanne (min, Mittel, max) über dem
  Ladestand; Tabelle der fünf schwächsten Zellen; Temperaturen von Akku, Ladegerät und
  Steckdose.
- Verlauf: Abweichung der schwächsten Zellen bei 80 % über die Ladevorgänge.
- Diagramme als eigenes SVG in Svelte, ohne neue Bibliothek (`package.json` hat heute keine).
- Ehrliche Beschriftung ([ADR 0014](../../adr/0014-keine-entwarnung-ohne-antwort.md)): „am Akku
  gemessen“, Lücken sichtbar, kein Wirkungsgrad. Ohne Plugin sagt die Karte, dass auf der
  SD-Karte nichts liegt.

## 3. Tests

- Kern: Parser mit erfundenen Dateien (vollständig, abgeschnitten, mit Lücke, mit `L`-Zeile,
  fremde Formatversion), Zusammenfassung und Zelltrend mit bekannten Zahlen.
- Plugin: die reinen Funktionen (Zeile formatieren, Zellstatistik, Ende erkennen) in einer
  eigenen Datei, die sich auch außerhalb des OVMS mit einem JS-Interpreter prüfen lässt.
- Leak-Test aus [ADR 0012](../../adr/0012-fahrzeugdaten-bleiben-privat.md) um die neuen Testdaten erweitern.

## 4. Erprobung am Auto

1. Plugin installieren, `script reload`, im Web-Editor prüfen, dass es geladen ist.
2. Einen Ladevorgang aufzeichnen, dabei einmal den Stecker ziehen (Ende über `pilot_off`).
3. Dateigröße und Zeitstempel mit `vfs ls` prüfen, die Datei in der App holen.
4. Prüfen, ob das Modul in dieser Zeit neu gestartet ist (`m.monotonic`).

## Entscheidungen (Marek, 05.12.2026)

Marek: „3. darf löschen, 4. nein. SOnst wie vorgeschlagen“

1. Zellvektoren alle 10 Minuten, ab 90 % angezeigtem Ladestand jede Minute.
2. Schreiben alle 10 Minuten während des Ladens und am Ende.
3. Die App darf Dateien nach dem Holen auf der SD-Karte löschen (Regeln in Abschnitt 2).
4. Es gibt keinen Zähler an der Ladestelle; der Wirkungsgrad bleibt draußen.
5. Zwei Dateien mit weniger als 5 Minuten Abstand führt die App zu einem Ladevorgang zusammen.
6. Gebaut wird auf `feat/ladeprotokoll`, abgezweigt von `feat/rdks`.
