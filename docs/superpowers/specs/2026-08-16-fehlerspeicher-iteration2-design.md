# Design-Spec: Fehlerspeicher-Tool Iteration 2 (Sternwarte 451)

- Datum: 2026-08-16
- Status: Entwurf, Design freigegeben (User "ja, passt")
- Teil von: Sternwarte-451
- Baut auf: `2026-08-13-fehlerspeicher-tool-design.md` (MVP) und den Live-Erkenntnissen vom 14.08.2026

## Ziel

Die am echten Auto gewonnenen Erkenntnisse in die App giessen: alle 8 direkt
erreichbaren Steuergeraete auslesen (inkl. der KWP2000-Karosseriemodule) und die
Reifendruecke anzeigen. Das ist die natuerliche Erweiterung des bestehenden
Fehlerspeicher-Lesers.

## Umfang dieser Iteration

1. **ECU-Liste auf 8 Module** erweitern, mit Protokoll-Kennzeichnung (UDS vs KWP).
2. **KWP2000-Protokoll** unterstuetzen (Session + Fehlerspeicher lesen + dekodieren).
3. **Reifendruck-Karte** ueber den OVMS-Befehl `tpms status`.

## NICHT-Umfang (bewusst vertagt)

- Die interaktive **"Steuergeraete suchen"-Scan-Funktion** (UDS+KWP+Sniff, RE-Filter).
  Braucht Live-Validierung am Auto, eigene Iteration.
- **Telemetrie-Broadcasts** (SOC 0x2D5, HV-Strom 0x508, Ladestatus 0x168, 0x2FF als
  Rohframe). Neue passive-CAN-Leseschicht, eigene Iteration.

## Randbedingung

Das Auto ist derzeit nicht am Bus. Alles wird gebaut und **gegen die realen
Mitschnitte vom 14.08.** unit-getestet (`~/tpms/rdks-*.txt`, `robust-scan.txt`);
der Live-Check am wachen Auto folgt spaeter. Zwei Dinge sind daher explizit
"am Auto zu verifizieren" (siehe Abschnitt Offene Punkte), veraendern aber das
Format nicht.

## 1. Datenmodell + ECU-Liste

`app/core/data/ecus.json`: neues Feld `protocol` ("uds" | "kwp") pro Eintrag.
`app/core/src/data.rs`: `Ecu` bekommt `protocol: Protocol` (Enum), `ecus()` mappt es.

Die 8 Module (Adressen + Protokoll am 14.08. gemessen, Funktionen per Teilenummer belegt):

| Name | icon | tx | rx | protocol |
|---|---|---|---|---|
| Batterie (BMS) | battery | 0x7E7 | 0x7EF | uds |
| Antrieb (CEPC) | gear | 0x7E5 | 0x7ED | uds |
| Drive Inverter | gear | 0x7E6 | 0x7EE | uds |
| Ladegeraet (NLG6) | plug | 0x61A | 0x483 | uds |
| Telematik (KOM) | radio | 0x75A | 0x4AB | uds |
| Kombiinstrument | gauge | 0x782 | 0x783 | kwp |
| Schalthebel | shift | 0x788 | 0x789 | kwp |
| Klimaregelung | climate | 0x7A2 | 0x7A3 | kwp |

`data.rs`-Test `ecus_loaded`: auf `len()==8` und alle 8 Adressen+Protokolle pruefen.
Icons: neue Keys (radio/gauge/shift/climate) im Frontend-Icon-Mapping ergaenzen
(Emoji, z.B. 📻/🎛️/🕹️/❄️); bei fehlendem Key bleibt der bestehende ❓-Fallback.

## 2. KWP2000-Protokoll (`app/core/src/ovms.rs`)

Der `read_all`-Lesepfad verzweigt anhand `protocol`:

**UDS-Zweig (unveraendert):** `190208` (bestaetigte Fehler, Maske 0x08). Antwort ueber
`parse_ovms_output` -> `parse_dtc_response` (SAM + 4-Byte-Records), Status mit SAM maskiert.

**KWP-Zweig (neu):** zwei Befehle in Folge an dieselbe tx/rx:
1. `1081` (KWP StartDiagnosticSession) -> muss positiv sein (sonst SshError/kein Modul).
2. `1802FF00` (readDTCByStatus, statusOfDTC=0x02 = requestStoredDTCAndStatus, groupOfDTC=0xFF00
   = alle Gruppen). Belegt fuer Mercedes durch rnd-ash/ecu_diagnostics und Boromatic/SpeckMobil.

Antwort-Parsing `parse_kwp_dtc_response(bytes)`:
- OVMS streift die Response-SID `0x58` ab (analog zum UDS-Fall, wo `59 02` abgestreift wird);
  die Nutzlast beginnt also beim `numberOfDTC`-Byte. Am 0-DTC-Fall bestaetigt (Antwort `00`).
- `bytes[0]` = numberOfDTC. Danach je Fehler **3 Byte: DTC-Hi, DTC-Lo, Status** (ISO 14230-3).
- Decode je DTC ueber den **vorhandenen** `dtc::decode_dtc_code(hi, lo)` -> `Pxxxx/Cxxxx/Bxxxx/Uxxxx`
  (SAE J2012, bit-identisch zu den ersten zwei UDS-Bytes). **Kein** Failure-Type-Byte, also
  kein `-XX`-Suffix bei KWP.
- Status-Byte wird **roh** uebernommen (die KWP-Statusbits sind herstellerspezifisch, NICHT die
  8 genormten UDS-Bits; keine Bit-Deutung anwenden).
- Defensiv: die 3-Byte-Records werden per `chunks_exact(3)` gelesen; wenn `numberOfDTC` nicht zur
  Zahl der gefundenen Records passt, wird die tatsaechliche Zahl genommen und das intern vermerkt
  (kein Absturz). Ein unvollstaendiges Rest-Byte wird verworfen.

Rueckgabe beider Zweige bleibt `OvmsResult::Data(bytes)`; die Zuordnung Data->DTCs macht ein
protokollabhaengiger Dekoder in `commands.rs` (UDS: `parse_dtc_response`, KWP: `parse_kwp_dtc_response`).

## 3. Datenfluss `read_all` (`app/src-tauri/src/commands.rs`)

Pro ECU:
- `protocol == Uds`: `ovms::request(cfg, tx, rx, "190208")` -> `dtc::parse_dtc_response`.
- `protocol == Kwp`: `ovms::request(cfg, tx, rx, "1081")` (Session), dann
  `ovms::request(cfg, tx, rx, "1802FF00")` -> `dtc::parse_kwp_dtc_response`.
- Ergebnis-Mapping auf `EcuState`/`FaultOut`. `FaultOut` bekommt zwei Ergaenzungen:
  - `is_kwp: bool` (Marker fuer die UI und fuer die Anzeige ohne `-XX`).
  - `status_raw: u8` (das rohe Status-Byte). Bei KWP ist das die einzige verlaessliche
    Status-Info, da die KWP-Statusbits herstellerspezifisch sind.
  - Bei **UDS** bleibt `status: DtcStatus` (8 dekodierte Bits, SAM-maskiert) massgeblich,
    `failure_type` gefuellt, `is_kwp=false`. Bei **KWP** ist `failure_type=0`, `status: DtcStatus`
    wird NICHT aus den KWP-Bits abgeleitet (Default/leer), stattdessen traegt `status_raw` das Byte.
- Frontend `FaultRow.svelte` verzweigt: UDS -> bestehende Chips (bestaetigt/sporadisch/Warnlampe
  + "Fehlerart XX"); KWP -> ein "Status 0xNN"-Chip (aus `status_raw`) + ein dezenter "KWP"-Marker,
  kein `-XX`. Rohcode (`display`) und ggf. Klartext wie bisher.

## 4. Reifendruck-Feature

**OVMS-Befehl (neu, kein `obdii request`):** `tpms status`. Reale Ausgabe (14.08.):
```
TPMS status              FL       FR       RL       RR
Alert level.....:        OK    ALERT    ALERT    ALERT
Pressure...[bar]:       2.4      2.4      2.4      2.4
```
`ovms::tpms_status(cfg) -> String` (shellt `tpms status`), Parser `parse_tpms_status(out)`:
- Zeile mit "Alert level" -> 4 Tokens (OK|ALERT) -> je Rad `Alert::Ok|Alert`.
- Zeile mit "Pressure" -> 4 Float-Tokens -> `bar: f32`.
- "no data available"-Fall (Auto schlaeft) -> `TpmsReport { available: false, .. }`.
- Rueckgabe: `TpmsReport { available: bool, wheels: [Wheel; 4] }` mit `Wheel { label, bar: Option<f32>, alert }`,
  Reihenfolge FL, FR, RL, RR.

**Tauri-Command:** `tyre_pressures(host, password) -> TpmsReport`.
**UI:** neue Svelte-Komponente `TyreCard.svelte`, vier Raeder in 2x2, Druck in bar, Ampel-Farbe
bei `Alert` (--danger) vs `Ok` (--ok), bei `available=false` ein "schlaeft/keine Daten"-Hinweis.
Platzierung: eigener Knopf "Reifendruck" neben "Fehler auslesen" (holt tyre_pressures), Karte oben.

## 5. Fehlerbehandlung

- Bus schlaeft / kein Modul: bestehende `OvmsResult`-Semantik (BusAsleep/NoResponse/SshError)
  gilt fuer beide Protokolle. Ein KWP-Modul, das die Session ablehnt, wird wie ein
  nicht-antwortendes Modul behandelt.
- `tpms status` ohne Daten -> `available:false`, kein Fehler.
- Rohbytes/Rohausgabe bleiben ueberall die Rueckfallanzeige (graceful degradation).

## 6. Tests

**Gegen reale Mitschnitte (14.08.):**
- KWP Session-OK + 0-DTC-Fall: `parse_kwp_dtc_response` auf `00` -> 0 Fehler (Schalthebel/Klima).
- `parse_tpms_status` auf die echte `tpms status`-Ausgabe -> FL Ok, FR/RL/RR Alert, alle 2.4 bar.
- `ecus_loaded` -> 8 Module, alle Adressen+Protokolle korrekt.

**Gegen synthetische KWP-Daten (Format aus ISO 14230-3 / SAE J2012 festnageln):**
- `parse_kwp_dtc_response` auf `02 01 43 20 84 15 40` -> 2 Fehler:
  `P0143` (status_raw 0x20) und `B0415` (status_raw 0x40); Decode ueber `decode_dtc_code`,
  Rohstatus erhalten, kein `-XX`. (Nachgerechnet: 0x01/0x43 -> P0143, 0x84/0x15 -> B0415.)
- Norm-Beispiel `$01 $43 -> P0143` als isolierter Decode-Testfall.
- `00` -> 0 Fehler (leere Liste), Grenzfall.

**Regression:** alle bestehenden Tests bleiben gruen (UDS-Pfad, obd_codes-Lookup, ovms-Hexdump).

## 7. Offene Punkte (am wachen Auto zu verifizieren, ohne das Format zu aendern)

1. **KWP-Status-Byte-Bits**: herstellerspezifisch; heute roh angezeigt. Bedeutung am realen
   KWP-Fehler pruefen (gestern hatten alle KWP-Module 0 Fehler).
2. **Exakter Service/Maske pro Modul**: `1802FF00` ist Mercedes-Standard und belegt; am Auto
   gegenpruefen, ob ein Modul abweicht (Fallback: `1800FF00`).
3. **OEM-Klartext** bleibt bei Body-Codes leer (wie schon bei UDS). Nur ueber CBF-Extraktion
   (jglim/CaesarSuite, rnd-ash/OpenVehicleDiag) gewinnbar, nicht Teil dieser Iteration.

## 8. Referenzen

- ISO 14230-3 (KWP2000, Service 0x18/0x13/0x17), SAE J2012 (2-Byte-DTC-Kodierung).
- rnd-ash/ecu_diagnostics (Rust-KWP2000, Mercedes) und Boromatic/SpeckMobil (Wire-Bytes `18 02 FF 00`).
- Reale Mitschnitte: `~/tpms/rdks-*.txt`, `~/tpms/robust-scan.txt` (Arbeitsordner außerhalb des Repos).
- Modul-Map + Erkenntnisse: Memory `project_smart451_tpms_sdr` (Stand 14.08.).
