# ADR 0016: Ladevorgänge zeichnet das Plugin ladelog451.js auf der SD-Karte des OVMS auf, die App holt sie auf Knopfdruck

- **Status:** Angenommen
- **Datum:** 05.12.2026
- **Entschieden von:** Marek, 05.12.2026: „3. darf löschen, 4. nein. SOnst wie vorgeschlagen“
  (Antwort auf die offenen Fragen der Spec)
- **Belege:** Spec [`2026-12-05-ladeprotokoll-design.md`](../superpowers/specs/2026-12-05-ladeprotokoll-design.md);
  OVMS-Quelltext 3.3.006 `vehicle_smarted.cpp` (`HandleCharging()`), `ed_can_poll.cpp`
  (`smarted_polls`, `PollReply_NLG6_ChargerAmps()`), OVMS-Doku `scripting.rst` (Abschnitte
  VFS und OvmsMetrics); `ovms-plugin/tpms451.js` als Vorbild; Arbeitsnotiz vom 05.12.2026
  (lokal, Messung während eines Ladevorgangs)

## Kontext

Marek am 05.12.2026: „Kann man für die Sternwarte etwas STatistik für den Ladevorgang
herausholen? Ladekurve? Leistung? Zellverhalten?“

Beim Laden ist das BMS wach, das smart-ED-Modul der Firmware fragt die 93 Zellspannungen alle
60 s ab (`xse.cell_interval_chg`, Standard 60), die Temperaturfühler alle 120 s und das
Ladegerät alle 3 bis 60 s (`smarted_polls`). Spannung, Strom und Leistung am Akku kommen
laufend vom Bus. Die Netzseite fehlt: Am 05.12.2026 standen Netzspannung und Netzströme auf 0,
`v.c.power` hing auf einem alten Wert, `v.c.efficiency` sprang zwischen 20 und 70 % (Spec,
Abschnitt „Was das OVMS beim Laden liefert“).

Die App fragt das OVMS nur auf Knopfdruck ab, in einer SSH-Sitzung je Vorgang
([ADR 0003](0003-eine-ssh-sitzung-je-vorgang.md)). Eine Dauerabfrage alle 3 s brachte am 26.09.2026
das Modul zum Absturz (ebd.). Geladen wird oft nachts per Timer, dann läuft die App nicht.

Ein Plugin läuft bereits auf dem Modul (`tpms451.js`, [ADR 0010](0010-reifendruck-ueber-ovms-plugin.md)).
Auf dem Modul steckt eine SD-Karte. Die Skript-Schnittstelle kann Metriken lesen
(`OvmsMetrics.GetValues`) und Dateien anhängen (`VFS.Save` mit `append: true`); die Doku warnt,
dass Schreiben das Modul kurz anhalten kann, und rät, während Fahrt oder Laden selten zu
schreiben.

## Entscheidung

1. **Aufzeichnen auf dem Modul.** Das Plugin `ladelog451.js` (`ovms-plugin/`) prüft jede Minute
   (`ticker.60`), ob geladen wird, und schreibt je Ladevorgang eine CSV-Datei unter
   `/sd/usr/sternwarte/ladung/`. Jede Minute eine Zeile mit Akkuwerten und Zellstatistik, alle
   10 Minuten und ab 90 % jede Minute alle Zellspannungen und Temperaturen (Format in der Spec).
2. **Nur lesen, nichts steuern.** Das Plugin liest ausschließlich über `OvmsMetrics`. Es ruft
   kein `OvmsCommand.Exec` auf, setzt keine Metriken, sendet nichts auf den Bus und löscht keine
   Dateien.
3. **Selten schreiben.** Zeilen sammeln sich im Speicher und werden alle 10 Minuten und am Ende
   des Ladevorgangs angehängt. Ohne eingehängte SD-Karte behält das Plugin höchstens 64 KB und
   markiert verworfene Zeilen.
4. **Abholen auf Knopfdruck.** Die Karte „Ladevorgänge“ liest in einer gestaffelten Sitzung
   (`vfs ls`, danach `vfs cat`) nur Dateien, die lokal fehlen oder noch offen waren, höchstens
   fünf je Knopfdruck, und legt sie im App-Datenverzeichnis unter `ladung/` ab. Auswertung im
   Rust-Kern (`charge.rs`).
5. **Die App räumt die SD-Karte auf.** Eine Datei wird beim nächsten Holen mit `vfs rm`
   gelöscht, wenn die lokale Kopie vorliegt, die Datei abgeschlossen ist und in der Größe zur
   Liste von `vfs ls` passt. Abgeschlossen: mit einer `E`-Zeile am Ende oder, seit der Ergänzung
   vom 05.12.2026, wenn `vfs ls` eine jüngere Ladedatei zeigt. Die jüngste Datei ohne `E`-Zeile
   bleibt stehen. Das Plugin selbst löscht nichts.
6. **Nur die Akkuseite.** Die App zeigt keine Netzwerte und keinen Wirkungsgrad.

## Konsequenzen

**Gewinn:** Jeder Ladevorgang wird aufgezeichnet, auch nachts, ohne dass die App läuft und ohne
zusätzliche Last durch SSH. Die Zellwerte über viele Ladevorgänge ergeben einen Trend für die
schwachen Zellen, unabhängig von der schwankenden SOH-Schätzung. Das Plugin verändert nichts
am Fahrzeug.

**Kosten und Risiken:**

- Ein zweites Plugin auf dem Modul. `script reload` lädt beide neu.
- Schreiben während des Ladens kann das Modul laut Doku kurz anhalten. Wie sich das bei
  10-Minuten-Blöcken auswirkt, ist am Modul ungeprüft.
- Startet das Modul während des Ladens neu, fehlen bis zu 10 Minuten, und der Ladevorgang
  verteilt sich auf zwei Dateien.
- Ob `vfs cat` Dateien von rund 120 KB über SSH zügig liefert, ist ungeprüft.
- Nach dem Aufräumen ist die lokale Kopie im App-Datenverzeichnis die einzige. Geht der Rechner
  verloren, sind die Ladevorgänge weg.
- `vfs rm` ist ein Schreibzugriff auf die SD-Karte des Moduls (nicht aufs Fahrzeug). Der
  Löschschutz aus [ADR 0005](0005-nur-lesen-ab-werk-und-loeschschutz.md) gilt für Fehlerspeicher
  und bleibt unberührt.
- Ladezeiten verraten Gewohnheiten; die Dateien bleiben lokal
  ([ADR 0012](0012-fahrzeugdaten-bleiben-privat.md)).
- Erprobt wäre das nur am eigenen Fahrzeug mit Firmware 3.3.006 und Ladegerät NLG6.

## Erwogene Alternativen

Erwogen in der Spec vom 05.12.2026:

- **Die App fragt während des Ladens regelmäßig ab:** kein neuer Code auf dem Modul, aber die App
  müsste den ganzen Ladevorgang laufen, auch nachts, und das Modul bekäme Dauerabfragen, die
  [ADR 0003](0003-eine-ssh-sitzung-je-vorgang.md) vermeiden will.
- **Erst am Ende schreiben:** kein Schreiben während des Ladens, aber ein Neustart des Moduls
  vernichtet den ganzen Ladevorgang, und der Speicherbedarf wächst mit der Ladedauer.
- **Daten über den OVMS-Server oder MQTT sammeln:** Die Fahrzeugdaten verließen das Heimnetz;
  das widerspricht [ADR 0012](0012-fahrzeugdaten-bleiben-privat.md).
- **Dateien nie löschen:** grob 12 MB im Jahr auf der SD-Karte; Marek hat das Löschen am
  05.12.2026 erlaubt.
- **Netzseite aus `v.c.*` mitschreiben:** verworfen, weil die Werte am 05.12.2026 nachweislich auf
  0 oder einem alten Stand hingen.

## Neu prüfen, wenn

- eine OVMS-Firmware die Netzseite des NLG6 verlässlich liefert,
- sich bei der Erprobung Hänger oder Neustarts des Moduls während des Schreibens zeigen,
- ein eigener Zähler an der Ladestelle dazukommt.

## Nachträge

- **05.12.2026, Installation und erste Aufzeichnung** (Arbeitsnotiz 05.12.2026, Commits 4c88bf6,
  c03f8d3, 2e6c247): Das Plugin läuft seit 05.12.2026 auf dem Modul, hochgeladen über den
  Webserver des OVMS (`/api/file`), eingetragen in `ovmsmain.js` wie `tpms451`. Die erste Datei
  zeigte: Beim Laden ohne Zündung kommen Zellspannungen, Fühler und Ladegerätwerte nicht frisch
  ins Modul (veraltet, BMS-Anfrage mit Zeitüberschreitung), nur die Werte vom Bus. Seit Version
  1.1 lässt das Plugin veraltete Messwerte leer. Das Zellverhalten beim Laden bleibt offen, bis
  geklärt ist, ob das BMS mit Zündung antwortet oder der Poller des Fahrzeugmoduls hängt.
- **05.12.2026, Dateien ohne `E`-Zeile** (Entscheidung Marek, Arbeitsnotiz 05.12.2026): Beim
  Einspielen von Version 1.1 endete die erste Datei durch `script reload` ohne `E`-Zeile, das
  Plugin begann eine neue. Nach der ursprünglichen Fassung von Nr. 5 wäre die alte Datei für
  immer auf der SD-Karte geblieben. Marek: „Ja, die App soll sie löschen dürfen“. Seitdem gilt
  eine Datei auch als abgeschlossen, wenn `vfs ls` eine jüngere Ladedatei zeigt.
- **05.12.2026, erste Erprobung der Karte „Ladevorgänge“** (Arbeitsnotiz 05.12.2026, Stand 57dfddd):
  Erstes Holen am Abend holte beide Dateien des Vormittags vollständig, die erste mit Merkdatei
  `.final`, die zweite mit `E`-Zeile. Beim nächsten Holen löschte die App beide auf der SD-Karte, danach
  meldete die Karte „Auf dem OVMS lagen keine Ladedateien.“ Die Meldung zum Aufräumen wurde nicht
  abgelesen, der Antworttext des Moduls auf `vfs rm` ist damit noch unbestätigt; er betrifft nur die
  Meldung, nicht die Sicherheit. Holen während einer Ladung und `m.monotonic` folgen beim nächsten Laden.
