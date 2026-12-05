# RDKS-Erweiterung (N88) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:test-driven-development. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Das Reifendruckkontroll-Steuergeraet (RDKS, N88) wird zehntes Modul der App: Fehler lesen und loeschen (Stufe 1), dazu eingelernte Sensor-IDs und Umgebungsdaten je Fehler (Stufe 2).

**Hintergrund (am 26.09.2026 am echten Auto belegt, Rohprotokolle nur lokal):**
- Adresse Anfrage 0x6B8, Antwort 0x4F8, KWP2000 ueber ISO-TP. Antwortet NUR bei eingeschalteter Zuendung (Kl.15); bei Zuendung aus Timeout.
- `1081` -> `50 81`; `1092` -> `50 92`; `14FF00` -> `54 FF 00` (Loeschen geht); `1802FF00` -> Fehlerliste; `2101` -> vier eingelernte Sensor-IDs; `1A87` -> DCX-Identifikation (Lieferant 0x6B = Schrader, Teil A 000 900 22 04).
- Umgebungsdaten `17 <hi> <lo>` liefert das Steuergeraet, aber der OVMS-Poller (`obdii can1 request device`) verwirft die Antwort: Er behandelt Service 0x17 als "8-Bit-PID" und erwartet `57 <hi>`, das RDKS antwortet `57 01 <hi> <lo> ...` (Quelle: OVMS `components/poller/src/vehicle_poller.h` POLL_TYPE_HAS_8BIT_PID, `vehicle_poller_isotp.cpp` Z. 392 bis 469). Deshalb Rohweg: Anfrage als rohes CAN-Frame senden, ISO-TP-Flusskontrolle selbst senden, Antwort per CAN-Log auf die SD-Karte mitschneiden, Datei per `vfs cat` lesen.

**Architecture:** Core-Crate (`app/core`, ohne WebKit testbar) bekommt: ECU-Eintrag mit neuen optionalen Feldern, modulbezogene Klartexte, KWP-Statusdeutung, neues Modul `rdks.rs` (Sensor-IDs, Umgebungsdaten, ISO-TP-Reassemblierung aus CRTD, Kommandoskript), und in `ovms.rs` einen Mehrbefehls-Lauf ueber EINE SSH-Sitzung. Tauri-Crate haengt das in `read_all`/`clear_dtc` ein. Frontend zeigt Hinweis, Sensor-IDs und Umgebungsdaten.

**Tech Stack:** Rust (core + Tauri 2), SvelteKit 2 / Svelte 5, serde. OVMS ueber System-SSH (sshpass).

## Global Constraints

- KEINE Geviertstriche oder Halbgeviertstriche als Satz- oder Gedankentrenner in Texten, Code oder Kommentaren. Echte Zahlenbereiche ausgenommen.
- Sichtbare Oberflaechentexte mit ECHTEN Umlauten. Code-Kommentare wie im Bestand (ASCII-Umschreibung ae/oe/ue ist dort ueblich).
- Klartexte in EIGENEN Worten (Projektregel: keine verbatimen OEM-Texte im Repo).
- Rohdaten immer anzeigen (graceful degradation): Fehlt Klartext oder Umgebungsdaten, darf die Anzeige nicht schlechter werden als heute.
- **OVMS schonen:** Das Modul stuerzte am 26.09. ab, als ein Skript alle ~3 s eine neue SSH-Sitzung oeffnete. Mehrere Befehle IMMER in EINER Sitzung buendeln (stdin), keine Polling-Schleifen, keine parallelen Sitzungen.
- **Keine neuen Schreibwege ohne Gate:** Loeschen bleibt hinter dem bestehenden CAN-Write-Schalter. Lesen der Umgebungsdaten sendet nur Lese-Anfragen (0x17) plus Flusskontrolle, das ist kein Gate-Fall, schreibt aber eine kleine Temp-Datei auf die SD-Karte, die danach geloescht wird.
- Keine FIN, keine IP-Adressen, keine Passwoerter in Code, Tests oder Doku.
- Farbvariablen nie doppelt belegen; nur bestehende Tokens (--ok, --danger, --warn, --muted, --border, --code, --mono).

**Verifikation:**
- Core: `cd ~/tpms/sternwarte-451/app/core && cargo test && cargo clippy -- -D warnings`
- Tauri: `cd ~/tpms/sternwarte-451/app/src-tauri && cargo build` (braucht webkit2gtk-4.1; wenn Systembibliotheken fehlen: NICHT per Paketmanager installieren, sondern melden)
- Frontend: `cd ~/tpms/sternwarte-451/app && npm ci && npm run build`
- Auf dem Rechner laeuft ggf. Systempflege: kein emerge, kein eselect, nichts unter /etc/portage.

## Echte Testdaten (26.09.2026)

OVMS-Poller-Ausgaben (Format wie `parse_ovms_output` erwartet):
- 1802FF00 mit 4 Fehlern: `6b8[4f8] 1802ff00: Response:\n04 a2 79 20 d1 31 20 d1 65 20 d1 64 20          | ..y .1 .e .d    \n`
  -> KWP-Codes B2279, U1131, U1165, U1164 (J2012-Dekodierung), Status je 0x20. Daimler-Hex (wie DAS/Xentry): A279, D131, D165, D164.
- 1802FF00 nach dem Loeschen: `6b8[4f8] 1802ff00: Response:\n00                                              | .\n` -> keine Fehler.
- 14FF00: `6b8[4f8] 14ff00: Response:\nff 00                                           | ..\n` -> Data.
- 2101: `6b8[4f8] 2101: Response:\n00 5c b3 8e 00 5c c7 91 00 5c d2 a4 00 5c e8 9b | .\\...\\...\\...\\..\n`
  -> Sensor-IDs (je 4 Byte big endian, Anzeige 7 Hex-Stellen): 05CB38E, 05CC791, 05CD2A4, 05CE89B. Die Reihenfolge ist die Einlernliste, NICHT die Radposition.
- Zuendung aus: `6b8[4f8] 3e01: ERROR: timeout waiting for poller/response` -> NoResponse.

CRTD-Rohmitschnitt (Zeilenformat von `vfs cat`, Filter 1:4f8 1:6b8; Kopfzeilen mit CXX/CVR ignorieren):
```
1790411954.358326 CXX OVMS CRTD
1790411954.358326 CVR 3.1
1790411954.369086 1CXX Info Type:vfs Format:crtd(discard) Filter:1:4f8 1:6b8  Vehicle:SE Path:/sd/n88.crtd
1790411962.569066 1T11 6B8 03 17 a2 79
1790411962.571072 1R11 4F8 10 10 57 01 a2 79 20 01
1790411962.575935 1T11 6B8 30 00 00
1790411962.579484 1R11 4F8 21 13 53 13 a2 10 0d ff
1790411962.591277 1R11 4F8 22 ff ff ff 0f 06 04 46
1790411971.567506 1T11 6B8 03 17 d1 65
1790411971.571031 1R11 4F8 10 10 57 01 d1 65 20 00
1790411971.572901 1T11 6B8 30 00 00
1790411971.579269 1R11 4F8 21 13 5d 13 95 11 4d 00
1790411971.591061 1R11 4F8 22 5c d2 a4 0f 06 04 46
1790412016.576072 1T11 6B8 03 17 d1 31
1790412016.578517 1R11 4F8 10 10 57 01 d1 31 20 00
1790412016.585523 1T11 6B8 30 00 00
1790412016.590408 1R11 4F8 21 13 53 13 53 01 ff 00
1790412016.598654 1R11 4F8 22 00 00 01 0f 06 04 46
1790412021.590349 1T11 6B8 03 17 d1 64
1790412021.598816 1R11 4F8 10 10 57 01 d1 64 20 00
1790412021.601007 1T11 6B8 30 00 00
1790412021.608797 1R11 4F8 21 13 5e 13 a3 13 0a 00
1790412021.618474 1R11 4F8 22 5c e8 9b 0f 06 04 46
```
Wichtig: ISO-TP-Laenge im First Frame ist 0x010 = 16 Byte Nutzdaten; alles hinter Byte 16 ist Fuellmuell (z.B. `0f 06 04 46`). Unvollstaendige Folgen (nur First Frame, weil die Flusskontrolle zu frueh kam) kommen real vor und muessen als "fehlt" erkannt werden, nicht als Datensatz.

Reassemblierte Nachrichten (16 Byte):
- `57 01 A2 79 20 | 01 13 53 13 A2 10 0D FF FF FF FF`
- `57 01 D1 31 20 | 00 13 53 13 53 01 FF 00 00 00 01`
- `57 01 D1 64 20 | 00 13 5E 13 A3 13 0A 00 5C E8 9B`
- `57 01 D1 65 20 | 00 13 5D 13 95 11 4D 00 5C D2 A4`

Deutung der 11 Umgebungsbytes e[0..11] (Daimler-Standard-Umgebungsdaten, 16 km je LSB; Faktor 16 als einziger mit allen Kilometerstaenden konsistent):
- e[0] unbekannt (A279: 01, sonst 00), roh durchreichen
- e[1..3] km beim ersten Auftreten = be16 * 16
- e[3..5] km beim letzten Auftreten = be16 * 16
- e[5] Haeufigkeit
- e[6] Fahrzyklen seit dem letzten Auftreten, 255 = gesaettigt ("255 oder mehr")
- e[7..11] fehlerspezifisch: bei U1162 bis U1165 die Sensor-ID (be32, 7 Hex-Stellen), FF FF FF FF = keine, sonst roh
Erwartet: A279 -> 16x, 79152..80416 km, 13 Zyklen, kein Sensor. D131 -> 1x, 79152..79152 km, 255+ Zyklen, Zusatz 00000001. D164 -> 19x, 79328..80432 km, 10 Zyklen, Sensor 05CE89B. D165 -> 17x, 79312..80208 km, 77 Zyklen, Sensor 05CD2A4.

## Klartexte (eigene Worte, nur fuer das RDKS)

Modulbezogen (NICHT global in smart_codes.json, damit gleichlautende Codes anderer Module keine RDKS-Texte bekommen):
- U1162: "Reifendrucksensor 1 (vorne links): Funkverbindung gestört" (Nummerierung abgeleitet aus U1164/U1165)
- U1163: "Reifendrucksensor 2 (vorne rechts): Funkverbindung gestört" (abgeleitet)
- U1164: "Reifendrucksensor 3 (hinten links): Funkverbindung gestört"
- U1165: "Reifendrucksensor 4 (hinten rechts): Funkverbindung gestört"
- B2279, U1131: kein Klartext bekannt. Anzeige: "RDKS-Fehler, Bedeutung nicht öffentlich dokumentiert".
Rad aus der Sensornummer: 1 VL, 2 VR, 3 HL, 4 HR (Werkstatt-Nummerierung A69/1 bis A69/4).

---

## Tasks

### Task 1: ECU-Eintrag und modulbezogene Daten (core)
Files: `app/core/data/ecus.json`, `app/core/src/data.rs`, neu `app/core/data/ecu_codes.json`
- [ ] Test zuerst: `ecus_loaded` auf 10 Module, neuer Eintrag `("RDKS", 0x6B8, 0x4F8, Protocol::Kwp)`.
- [ ] ecus.json: `{ "name": "Reifendruckkontrolle (RDKS)", "icon": "tyre", "tx": "0x6B8", "rx": "0x4F8", "note": "Reifendruck-Steuergerät", "protocol": "kwp", "key": "rdks", "hint": "Antwortet nur bei eingeschalteter Zündung." }`. Neue Felder `key` und `hint` optional (`#[serde(default)]`), `Ecu` bekommt `key: Option<String>`, `hint: Option<String>`.
- [ ] `ecu_codes.json` = `{ "rdks": { "U1162": "...", ... } }` mit den Texten oben; `pub fn ecu_desc(key: &str, code: &str) -> Option<String>`; Tests: Treffer U1164 fuer "rdks", kein Treffer fuer anderen key.
- [ ] `pub fn daimler_hex(b1: u8, b2: u8) -> String` (z.B. "D164") oder im dtc.rs, siehe Task 2.

### Task 2: KWP-Deutung (core, dtc.rs)
- [ ] `DecodedKwpDtc` bekommt `oem_hex: String` (die zwei Rohbytes als 4 Hex-Stellen, "D164").
- [ ] `pub fn kwp_status_text(status: u8) -> String` nach ISO 14230-3 (Bits 6..5: 00 "kein Fehler erkannt", 01 "gespeichert, aktuell nicht vorhanden", 10 "sporadisch", 11 "aktuell vorhanden"; Bit 7 zusaetzlich "Warnlampe angefordert"). Tests mit 0x20, 0x60, 0xE0, 0x40.
- [ ] Test mit der echten 1802FF00-Antwort (4 Fehler, Reihenfolge B2279, U1131, U1165, U1164, oem_hex A279, D131, D165, D164).

### Task 3: rdks.rs (core, neu)
- [ ] `pub fn parse_sensor_ids(bytes: &[u8]) -> Vec<String>` (4-Byte-Gruppen, `format!("{:07X}")`), Test mit 2101.
- [ ] `pub struct EnvData { first_km: u32, last_km: u32, count: u8, cycles_since_last: u8, cycles_saturated: bool, sensor_id: Option<String>, extra_raw: String, lead_raw: u8 }` plus `wheel: Option<String>` (aus dem DTC-Code U1162..U1165 -> "vorne links"...). `pub fn parse_env_response(msg: &[u8]) -> Option<(u8,u8,u8,EnvData)>` fuer eine reassemblierte 0x57-Nachricht (liefert DTC hi, lo, Status, Daten). Tests: alle vier echten Nachrichten mit den erwarteten Werten oben.
- [ ] `pub fn reassemble_isotp(crtd: &str, rx: u16) -> Vec<Vec<u8>>`: nur Zeilen `... 1R11 <RX> ...`; SF (PCI 0x0L), FF (0x1L LL) plus CF (0x2n) bis Laenge erreicht; unvollstaendige Folgen verwerfen; Fuellbytes abschneiden. Tests: der CRTD-Block oben ergibt genau die vier Nachrichten; ein Block mit nur First Frame ergibt nichts.
- [ ] `pub fn env_script(tx: u16, rx: u16, dtcs: &[(u8,u8)], path: &str) -> Vec<String>`: Befehlsfolge fuer EINE SSH-Sitzung: `can log start vfs crtd <path> 1:<rx> 1:<tx>`; je DTC `script eval '...'` mit rohem Single Frame `03 17 hi lo`, JS-Wartezeit ca. 30 ms (`var t=Date.now(); while(Date.now()-t<30){}`), Flusskontrolle `30 00 00`, danach ca. 150 ms warten; dann `can log stop`, `vfs cat <path>`, `vfs rm <path>`. Kommando fuer rohes Senden: `can can1 tx standard <tx hex> <bytes...>`. Test: Skript enthaelt je DTC genau eine Anfrage und eine Flusskontrolle, keine IP/kein Passwort.

### Task 4: ovms.rs Mehrbefehls-Sitzung (core)
- [ ] `fn run_ovms_script(cfg, lines: &[String]) -> Result<String,String>`: ssh OHNE Kommandoargument, Befehle ueber stdin (wie `printf 'a\nb\n' | ssh ...`), Ausgabe gesammelt. Gleiche LEGACY-Optionen wie `run_ovms`.
- [ ] `pub fn read_env_data(cfg, tx, rx, dtcs) -> Vec<(u8,u8,EnvData)>`: env_script ausfuehren, `reassemble_isotp`, `parse_env_response`; fehlende DTC EINMAL in einer zweiten Sitzung nachholen; bei Fehler (keine SD, kein Log) leere Liste, nie Panik.
- [ ] `pub fn sensor_ids(cfg, tx, rx) -> Vec<String>` ueber `request(..., "2101")`.
- [ ] Unit-Tests nur fuer die reinen Funktionen (kein echtes SSH im Test).

### Task 5: Tauri (src-tauri/commands.rs)
- [ ] `FaultOut` bekommt `oem_hex: Option<String>`, `status_text: Option<String>` (KWP), `env: Option<EnvOut>` (serde-Struktur aus EnvData inkl. wheel).
- [ ] `EcuReport` bekommt `hint: Option<String>` und `sensor_ids: Vec<String>` (leer, wenn nicht RDKS oder nicht lesbar).
- [ ] `to_fault_kwp` nimmt den ECU-key; Beschreibung Reihenfolge: `ecu_desc(key)` vor `smart_desc` vor `generic_desc`. Fuer das RDKS ohne Treffer der feste Text "RDKS-Fehler, Bedeutung nicht öffentlich dokumentiert." statt generischer (falscher) SAE-Texte.
- [ ] In `read_faults`: fuer key "rdks" nach erfolgreichem 1802FF00 zusaetzlich `sensor_ids` und (nur wenn Fehler vorhanden) `read_env_data` in EINER weiteren Sitzung. Bei NoResponse keine weiteren Anfragen.
- [ ] `clear_dtc` bleibt wie es ist (1092 + 14FF00 ist fuer das RDKS am 26.09. live bestaetigt); nur Kommentar ergaenzen.
- [ ] `cargo build` in src-tauri.

### Task 6: Frontend
- [ ] `types.ts`: Fault um `oem_hex`, `status_text`, `env` erweitern; EcuReport um `hint`, `sensor_ids`.
- [ ] `EcuCard.svelte`: Hinweis `hint` zeigen, wenn Zustand NoResponse oder Asleep; Sensor-IDs als kleine Zeile ("Eingelernte Sensoren: 05CB38E · 05CC791 · ...").
- [ ] `FaultRow.svelte`: Daimler-Code klein neben dem Code ("Daimler D164"); Statustext statt nur Rohstatus (Rohstatus als title/Chip behalten); Umgebungsdaten-Zeile: "19× aufgetreten · zuerst bei 79 328 km · zuletzt bei 80 432 km · vor 10 Fahrzyklen · Sensor 05CE89B (hinten links)"; bei 255 "vor 255 oder mehr Fahrzyklen".
- [ ] `npm ci && npm run build` ohne Fehler.

### Task 7: Abschluss
- [ ] Alle Verifikationskommandos gruen, Commits je Task auf Branch `feat/rdks`, Leak-Scan vor Push (keine FIN, keine IPs, kein WLAN-/Modul-Passwort, keine internen Hostnamen).

---

## Nachtrag 26.09.2026 nachmittags: Zeitangaben auf Knopfdruck, Mitschnitt nur experimentell

**Anlass:** Der Mitschnitt-Weg (`can log start vfs` / `can log stop`) liess das OVMS am 26.09. um 14:42:57 abstuerzen
(LoadProhibited im Task "OVMS Events", Event `ticker.1@canlog`, Firmware 3.3.006-172). Ausserdem blockierte der alte
synchrone read_all das Fenster (inzwischen behoben). Marek entschied: Mitschnitt-Weg nur noch als experimenteller Knopf.

**Neu belegt (26.09., Zuendung an):** UDS-Extended-Data `19 06 <DTC 3 Byte> FF` funktioniert ueber den normalen
OVMS-Poller (Service 0x19 hat 8-Bit-PID 0x06, die Antwort `59 06 ...` passt). Echte Antworten (Poller-Format):
- Ladegeraet NLG6 (0x61A/0x483), DTC P0D28-FB: `61a[483] 19060d28fbff: Response:\n0d 28 fb 28 01 01 13 a3 13 a3 09 28 02 02 04 6b | .(.(.......(...k\n01 03 03 ff 70 4a 00 00 00 00 00 00 00 00 0f 4f | ....pJ.........O\n09 7c 0a 08 09 6d ff 03 03 04 6b 01 03 03 ff 6f | .|...m....k....o\n4a 00 00 00 00 00 00 00 00 0f 4e 09 86 0a 00 09 | J.........N.....\n63 ff 00 01 1f 01 80 00 00 00 00 01 86 3b b9 d4 | c............;..\nb9 27 54 26 19 10 33 00 00 c0                   | .'T&..3...      \n`
  -> DTC 0D 28 FB, Status 28, Record 01: `01 13 A3 13 A3 09 28` = b0 01, km erstes 0x13A3*16 = 80432, km letztes 80432, Haeufigkeit 9, Zyklen seit 0x28 = 40. Danach weitere Records (02 ...) herstellerspezifisch, roh durchreichen.
- Telematik KOM (0x75A/0x4AB), DTC U0100-00: `75a[4ab] 1906c10000ff: Response:\nc1 00 00 28 01 00 13 a7 13 a7 01 09             | ...(........    \n`
  -> Record 01: `00 13 A7 13 A7 01 09` = km 80496/80496, 1x, vor 9 Zyklen.
- HV-Crashsensor CSHV (0x62D/0x62F), DTC B1F67-16: `62d[62f] 19069f6716ff: Response:\n9f 67 16 08 01 ff ff ff ff                      | .g.......       \n`
  -> Record 01 nur FF: "keine Zeitangaben gespeichert".
- `19 04` (Snapshot) liefert bei allen drei NRC 0x12, nicht verwenden.
- KWP-Klima (0x7A2/0x7A3) Umgebungsdaten `17 90 88` (nur per Rohweg): `57 01 90 88 20 | 01 13 9E 13 A6 02 17` (12 Byte,
  kein Sensorfeld) -> 80352..80480 km, 2x, vor 23 Zyklen. Die Klima verlangt die Flusskontrolle deutlich schneller als 300 ms.

**Tasks (Nachtrag):**
- N1 core: `parse_extended_record(bytes) -> Option<TimeInfo>` fuer UDS-1906-Antworten (DTC 3 Byte + Status + Record-Nr 01 + 7 Byte), gemeinsamer Typ fuer UDS und KWP (`first_km`, `last_km`, `count`, `cycles_since_last`, `cycles_saturated`, `lead_raw`, dazu bei KWP `sensor_id`/`wheel`/`extra_raw` wie bisher). Nur FF -> None bzw. "nicht gespeichert". KWP-Umgebungsdaten auch fuer Nicht-RDKS-Module (7 Byte ohne Sensorfeld, Laenge aus dem ISO-TP-Rahmen) korrekt parsen.
- N2 core: `read_times_uds(cfg, tx, rx, dtcs)` fragt `1906<DTC>FF` fuer alle Fehler in EINER SSH-Sitzung (stdin-Skript mit obdii-Befehlen, KEIN CAN-Log). `read_times_kwp(...)` = bisheriger Mitschnitt-Weg, fuer alle KWP-Module (nicht nur RDKS), Flusskontrolle dreifach sofort hintereinander senden (bewaehrt: Frames zur falschen Zeit ignoriert das Steuergeraet), ohne JS-Warteschleifen vor der Flusskontrolle.
- N3 tauri: `read_all` liest KEINE Umgebungsdaten mehr (nur Fehler, beim RDKS zusaetzlich Sensor-IDs ueber 2101 im normalen Poller-Weg). Neues Kommando `read_times(host, password, name, experimental: bool)` liefert den EcuReport mit Zeitangaben: UDS immer, KWP nur wenn `experimental == true`, sonst Hinweis.
- N4 ui: je Karte mit Fehlern Knopf "Zeitangaben lesen". Bei KWP-Modulen vorher In-App-Bestaetigung (kein nativer Dialog): "Experimentell: nutzt einen kurzen Mitschnitt auf der SD-Karte des OVMS. Das hat am 26.09. einmal einen Neustart des OVMS ausgeloest (harmlos fuers Auto, dauert Sekunden). Trotzdem lesen?". Anzeige je Fehler: "9× aufgetreten · zuerst bei ca. 80 432 km · zuletzt bei ca. 80 432 km · vor 40 Fahrzyklen", Fusszeile "Datum und Uhrzeit speichern die Steuergeräte nicht, nur den Kilometerstand (auf 16 km genau)."
- Tests mit den echten Antworten oben; alle Verifikationskommandos; Commit je Task; kein Push.

---

## Sicherheitsrunde (26.09.2026 abends, Mareks Entscheidung)

Grundlage: interne Haftungsanalyse (lokal, nicht im Repo) mit Textvorschlägen. Marek entschied:
sicherheitsrelevante Steuergeräte bleiben löschbar, aber mit **zweiter, eigener Rückfrage**.

- S1 **Sicherheitsklasse je Modul.** `ecus.json` bekommt `"safety": true` für Crash-Hochvoltabschaltung (CSHV),
  Hochvolt-Batterie (BMS), ESP/ABS und elektrische Lenkung (EPS). `clear_dtc` verlangt für diese Module im Backend
  einen ausdrücklichen Parameter `confirm_safety: true`, sonst Abbruch mit Meldung (nicht nur in der Oberfläche).
  "Alle Fehler löschen" überspringt Sicherheitsmodule und nennt sie in der Abschlussmeldung ("… übersprungen,
  bitte einzeln löschen").
- S2 **Konkrete Löschdialoge** (In-App, keine nativen Dialoge, "Abbrechen" hat den Fokus):
  Stufe 1 für jedes Modul: "Fehlerspeicher von <Gerät> löschen? Löschen behebt keinen Fehler. Besteht die Ursache
  fort, kommt der Eintrag wieder. Kilometerstand, Häufigkeit und Zeitangaben, die eine Werkstatt braucht, gehen
  verloren (vorher wird ein Befund gespeichert). Nur am eigenen Fahrzeug oder mit Zustimmung des Eigentümers."
  Stufe 2 zusätzlich bei Sicherheitsmodulen: "<Gerät> ist sicherheitsrelevant. Einträge hier sollten in einer
  Fachwerkstatt geklärt werden, bevor sie gelöscht werden. Trotzdem löschen?" mit Knöpfen "Abbrechen" und
  "Ja, trotzdem löschen".
  Beim Einschalten von CAN-Write eine kurze Rückfrage (Schreibzugriff, nur am stehenden Fahrzeug); der Schalter
  steht bei jedem Start auf Nur-Lesen (prüfen, dass nichts ihn speichert).
- S3 **Stillstandsprüfung** vor jedem Löschen: in derselben SSH-Sitzung wie das Löschen zuerst
  `metrics list v.p.speed` lesen; ist die Geschwindigkeit größer als 0 (Einheit aus der Ausgabe) oder nicht
  lesbar, NICHT löschen, Meldung "Nur am stehenden Fahrzeug". Tests mit Ausgaben wie
  `v.p.speed                                0km/h` und `…12km/h`, leer.
- S4 **Befund sichern** vor jedem Löschen: JSON-Datei im App-Datenverzeichnis `befunde/<Zeitstempel>_<Gerät>.json`
  mit Zeit, Gerät, Adressen, Rohantwort, dekodierten Codes, Klartexten, Status und ggf. Zeitangaben aus der
  Oberfläche. Pfad in der Abschlussmeldung nennen. Ohne erfolgreiches Sichern kein Löschen.
- S5 **Reifenkarte**: Hinweis "Die Anzeige ersetzt nicht die Reifendruckkontrolle des Fahrzeugs. Maßgeblich ist
  die Warnlampe im Kombiinstrument." Gleicher Satz als Kommentar im Kopf von `ovms-plugin/tpms451.js` (ohne das
  Plugin-Verhalten zu ändern).
- S6 **Einmaliger Starthinweis** (modal vor dem ersten Verbindungsaufbau, Knöpfe "Beenden" und "Verstanden",
  gespeicherte Hinweisversion `notice_version` neben `conn.json`; Textänderung = Version erhöhen). Text:
  "Bevor es losgeht. Sternwarte 451 ist ein privates Hobbyprojekt: experimentell, ohne Gewähr und nicht mit smart,
  Mercedes-Benz oder dem OVMS-Projekt verbunden." Dann als Liste: nur am stehenden Fahrzeug (Zündung an, nicht
  fahrbereit, Feststellbremse, nie während der Fahrt); ab Werk nur Lesen, Löschen erst nach CAN-Write und mit
  Rückfrage, Schalter springt bei jedem Start zurück; Löschen behebt keinen Fehler und vernichtet Hinweise für die
  Werkstatt, sicherheitsrelevante Einträge (Hochvolt, Crash-Hochvoltabschaltung, ESP/ABS, Lenkung) in einer
  Fachwerkstatt klären; nur am eigenen Fahrzeug oder mit Zustimmung des Eigentümers; Reifendrücke ersetzen nicht
  die Reifendruckkontrolle; Hochvolt ist lebensgefährlich, keine Anleitung für Arbeiten am Fahrzeug; das OVMS kann
  unter Dauerlast neu starten, bisher ohne erkennbare Folgen für das Auto, garantiert ist das nicht. Letzte Zeile:
  "Lizenz, Haftung und Herkunft: siehe README."
- S7 **Experimenteller KWP-Mitschnitt vorübergehend aus.** Die JS-Ausführung in `capture.rs` nutzt
  `OvmsCommand.Exec` mit Ausgabe plus `print` in einem `script eval` über SSH; genau dieses Muster löste am
  26.09. um 14:58 den Task-Watchdog "OVMS DukTape" aus (Neustart). Bis zu einem sicheren Umbau und einem Test am
  Auto: Backend lehnt `experimental` für KWP mit klarer Meldung ab, der Knopf ist deaktiviert mit Erklärung.
  UDS-Zeitangaben (19 06, normaler Poller) bleiben.
- S8 **Doku**: README-Abschnitt "Haftung und Sicherheit" (Deutsch, darunter Englisch) nach der internen Vorlage
  ersetzen; Hinweis auf die OVMS-Einstellung `xse canwrite` (smart-ED-Modul sendet erst damit); alle
  "harmlos"-Aussagen in `app/README.md` entschärfen ("bisher ohne erkennbare Folgen, nicht garantiert").
- S0 **Auslesen in EINER SSH-Sitzung** (vor allen anderen Punkten): `read_all` öffnet heute rund 21 Anmeldungen
  nacheinander. Umbau: Bus-Trait mit `session(&[(tx, rx, req)])`, ein stdin-Skript mit allen obdii-Zeilen (je
  KWP-Modul `1081` und `1802FF00`, je UDS-Modul `190208`, beim RDKS zusätzlich `2101`), Zuordnung der Antworten
  über die Kopfzeile `<tx>[<rx>] <req>:`, Zeitgrenze wächst mit der Befehlszahl. Gleiches für `clear_dtc`
  (Geschwindigkeitsprüfung, `1092`, Löschen, Nachlesen in einer Sitzung). Tests mit echten Mehrbefehls-Ausgaben.
- S9 **Airbag nur lesend**: neues Modul "Airbag / Rückhaltesysteme (sehr wahrscheinlich)" 0x7A4/0x7A5, KWP,
  key "airbag", Hinweis Zündung, Feld `read_only: true`: kein Löschknopf, `clear_dtc` lehnt im Backend ab,
  "Alle löschen" überspringt es. Echte Antwort `7a4[7a5] 1802ff00: Response:\n00  | .\n` (0 Fehler),
  `1A87` -> Teilenummer A 451 901 25 01.
