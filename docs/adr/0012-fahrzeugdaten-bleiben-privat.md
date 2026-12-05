# ADR 0012: Fahrzeug- und Zugangsdaten bleiben lokal, ins Repo kommen nur geprüfte Auszüge

- **Status:** Angenommen
- **Datum:** 09.08.2026 (Sperren in `.gitignore` und Abschnitt „NIEMALS committen“ im ersten Commit); 13.08.2026 (Zugangsdaten nur im Konfigurationsverzeichnis der App); 26.09.2026 (Regel für Code, Tests und Doku, Testdaten-Prüfung, Prüfung vor dem Push)
- **Entschieden von:** Marek
- **Belege:** 304e1e0, e8338f3, 472cec1, 1260b23 (Spezifikation, Abschnitt „Sicherheit“), 0afd67d (MVP-Plan, Vorgaben), 6224e79 und 9871e40 (RDKS-Plan, „Global Constraints“ und Task 7), 42bed5d, 90015fb, c1e0de0, 466e08f, 0d18b28, 97e6097, 1537e07, f4db5c2, `.gitignore`, `README.md` (Abschnitt „NIEMALS committen“), `app/README.md` (Abschnitt „Sicherheit und Datenschutz“), `app/src-tauri/src/config.rs` (`save_config()`), `app/core/src/testdata.rs` (`real_sessions_carry_no_vehicle_identity_or_mileage_metric`), `BACKLOG.md` (Abschnitt „Vor einer Veröffentlichung“), Arbeitsnotizen vom 09.08., 12.08., 26.09. und 23.10.2026 (lokal)

## Kontext

Wer am smart 451 mitschneidet, hält persönliche Daten in der Hand. Die FIN steht im Klartext auf
dem Bus: als ASCII in der Botschaft 0x560 (Arbeitsnotiz 12.08.2026, Spezifikation vom 13.08.2026)
und in Teilen in 0x6FA (Arbeitsnotiz 26.09.2026, Kommentar in `testdata.rs`). Das OVMS führt sie
zusätzlich in der Metrik `xse.mybms.batt.vin`, die `metrics list xse` mit ausgibt (`BACKLOG.md`,
1537e07). Die Zeitangaben der Fehler (UDS `19 06`, KWP `17`) speichern Kilometerstände auf 16 km
genau, die RDKS-Diagnose liefert die IDs der eingelernten Reifensensoren (`21 01`).

Dazu kommen Zugangsdaten (Modul-Passwort, WLAN- und SSH-Zugang in einem eigenen Abfrageskript,
Server-Zugangsdaten in der OVMS-Konfiguration; `README.md`, Arbeitsnotiz 09.08.2026) sowie
Adressen und Namen der Geräte im Heimnetz. Das Repo liegt seit dem 09.08.2026 privat auf GitHub,
bewusst so lange, bis etwas Vorzeigbares da ist (Arbeitsnotiz). Was einmal in einem Commit steht,
bleibt in der Historie, auch wenn eine spätere Fassung es entfernt (0d18b28 zu 466e08f).

## Entscheidung

1. **Sperren in `.gitignore`.** Seit dem ersten Commit (304e1e0) sind CAN-Mitschnitte und Logs
   (`*.crtd`, `*.jsonl`, `*.log`, `*.dat`, `*.pcap`, `logs/`, `dumps/`), das Abfrageskript mit
   Zugangsdaten (`ovms-poll.sh`), Inventare (`*inventar*.md`), `*secret*` und `.env*` gesperrt.
   e8338f3 ergänzte RE-Snapshots (`snapshot*`, `re-*aktiv*.txt`), 472cec1 den Arbeitsstand der
   spec-getriebenen Arbeit (`.superpowers/`), 97e6097 die internen Arbeitspapiere (`docs/haftung/`,
   `docs/steuergeraete/`). Mitschnitte und Auswertungen liegen in einem Arbeitsordner außerhalb
   des Repos (Arbeitsnotiz 12.08.2026).
2. **Zugangsdaten nur lokal.** Host und Modul-Passwort stehen in `conn.json` im
   Konfigurationsverzeichnis der App (`save_config()`), das Passwort geht über die Umgebung an
   `sshpass` (90015fb, [ADR 0002](0002-ssh-transport-mit-sshpass.md)). Befunde vor dem Löschen,
   mit Rohantwort, Zeitangaben und beim RDKS den Sensor-IDs, schreibt die App ins
   App-Datenverzeichnis (`befunde/`, c1e0de0). Die FIN ist laut `app/README.md` „nicht Teil
   dieses Werkzeugs“.
3. **Code, Tests und Doku ohne FIN, IP-Adressen und Passwörter**, so die Vorgabe im RDKS-Plan
   (6224e79, Global Constraints). Der Leak-Scan vor dem Push (Task 7) führte interne Hostnamen
   von Anfang an; 9871e40 ersetzte die beiden Namen dort durch „keine internen Hostnamen“.
   Beispiele nennen „Name oder Adresse des OVMS im lokalen Netz“ (42bed5d).
4. **Echte Sitzungen nur als geprüfte Auszüge.** `testdata.rs` bindet echte OVMS-Ausgaben ein, ohne
   Zeilen zu 0x560 und 0x6FA, ohne `1A87`-Antworten (Teilenummern) und ohne `v.p.odometer`. Der Test
   `real_sessions_carry_no_vehicle_identity_or_mileage_metric` sucht in allen eingebundenen
   Sitzungen nach `odometer`, `wme` (Anfang der smart-FIN), `560[`, `6fa[` und `1a87:` (0d18b28).
   Seit f4db5c2 prüft der Test auch die Zellwerte-Sitzungen und sucht zusätzlich nach `mybms`
   und `vin`.
5. **Prüfung vor jedem Push** auf FIN, IP-Adressen, WLAN- und Modul-Passwort und interne Hostnamen
   (Arbeitsnotiz 09.08.2026, RDKS-Plan Task 7).
6. **Erst bereinigen, dann veröffentlichen.** Vor einer Veröffentlichung sind die Punkte unter
   „Vor einer Veröffentlichung“ in `BACKLOG.md` zu erledigen, darunter die Bereinigung der
   Git-Historie und erfundene Sensor-IDs in den Testdaten.

## Konsequenzen

**Gewinn:** Rohdaten mit FIN bleiben schon beim `git add` draußen. Die Tests arbeiten mit echten
Ausgaben des Moduls, und der Test schlägt an, sobald eine in `testdata.rs` eingebundene Sitzung
FIN, FIN-Botschaften oder Kilometerstand-Metrik enthält.

**Kosten und Risiken:**

- Die Regel wirkt erst ab dem jeweiligen Commit. Laut `BACKLOG.md` enthält die Historie eine private
  IP-Adresse (entfernt mit 42bed5d), zwei interne Hostnamen und einen Kilometerstand (466e08f).
- Stand HEAD f4db5c2 stehen interne Namen auch in aktuellen Dateien: der voreingestellte mDNS-Name
  des OVMS in `app/src/lib/stores.ts`, `app/src/routes/+page.svelte`,
  `app/src/lib/components/SettingsDialog.svelte` und im MVP-Plan
  ([ADR 0015](0015-ovms-ueber-mdns-namen.md)), der Name eines eigenen Servers in `app/README.md`
  und in der Spezifikation vom 13.08.2026.
- Die IDs der eigenen Reifensensoren stehen in mehr Dateien als den Testdaten: in Tests von
  `app/core/src/ovms.rs`, `rdks.rs`, `times.rs`, `capture.rs`, `app/src-tauri/src/commands.rs` und
  `app/src/lib/format.test.mjs`, in `tools/zeitleiste.py` (seit 304e1e0) und im RDKS-Plan.
- Zeitangaben in Testdaten, Code-Kommentaren und im RDKS-Plan enthalten Kilometerstände des
  Fahrzeugs auf 16 km genau; `testdata.rs` sagt das offen.
- Der Test deckt Kilometerstand-Metrik, FIN und FIN-Botschaften ab. Hostnamen und Sensor-IDs prüft
  er trotz des Kommentars „kein Hostname (Test unten)“ nicht. Die Prüfung vor dem Push ist
  Handarbeit, das Repo hat dafür keinen automatischen Schritt.
- Einzelne Commits tragen Klarnamen und private Mailadressen; `BACKLOG.md` sieht vor, sie
  gegebenenfalls durch die noreply-Adresse von GitHub zu ersetzen.

## Erwogene Alternativen

Keine belegt erwogen.

## Neu prüfen, wenn

- das Repo veröffentlicht werden soll: vorher Historie bereinigen, die Punkte aus `BACKLOG.md` und
  die oben genannten Fundstellen in aktuellen Dateien abarbeiten.
- eine neue Funktion Metriken oder Antworten liest, die FIN oder Kilometerstand tragen können.

## Nachträge

- **23.10.2026** ([ADR 0011](0011-zellwerte-aus-ovms-metriken.md); `BACKLOG.md`, 1537e07;
  f4db5c2): `metrics list xse` gibt unter `xse.mybms.batt.vin` die FIN aus. Die
  Zellwerte-Anzeige fragt deshalb gezielt `metrics list v.b.` ab, das alle `xse.v.b.*` mit
  liefert; die FIN erscheint weder in der Oberfläche noch in Befunden.
- **23.10.2026** (Bauschritt 2; f913ae9): Die echte Status-Sitzung
  `app/core/testdata/ovms_status_asleep_session.txt` enthält `v.p.odometer`, der Wert ist durch den
  Platzhalter `12345km` ersetzt. Ein eigener Test in `app/core/src/testdata.rs` lässt in dieser Datei
  nur das Echo und die Zeile mit dem Platzhalter zu; für alle anderen Sitzungen bleibt
  `v.p.odometer` gesperrt (Regel 4).
- **05.12.2026** (Vorbereitung der Veröffentlichung, Zweig `release/oeffentlich`): Die IDs der eigenen
  Reifensensoren sind in allen Dateien durch erfundene ersetzt (je die letzten zwei Byte, alle
  Schreibweisen). Lokale Pfade, der mDNS-Name des eigenen OVMS und der Name des
  Entwicklungsrechners stehen nicht mehr in Plänen, Specs und `dbc/gen_dbc.py`. Kilometerstände in
  den Zeitangaben der Testdaten bleiben (16-km-Raster, ohne Bezug zur FIN), wie unter
  „Kosten und Risiken“ beschrieben. Die Historie wird nicht umgeschrieben: Das öffentliche Repo
  beginnt mit einem einzigen Commit aus dem bereinigten Stand, das bisherige bleibt privat.
