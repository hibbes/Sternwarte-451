# DBC v0.2 - reverse-engineerte Fahr-Signale (12.08.2026)

Aus dem ersten echten Fahr-Dump (`can-drive-20260812.crtd`, 298 MB, 6.350.837
Frames, ~43 h mit 10 Fahrsegmenten / ~36 min Fahrt) wurden bisher unbekannte
Broadcast-IDs entschluesselt.

## Methode

1. `tools/re_prep.py` dekodiert die bekannten Referenzsignale aus `smart451.dbc`
   (Speed, Throttle, RealSOC, HV_current, HV_voltage, Gear_raw, Powerflow …),
   erkennt Fahrsegmente und schreibt je Ziel-ID eine ausgerichtete Zeitreihe
   (`id_<ID>.csv`, ~5 Hz waehrend der Fahrt) plus Byte-Statistik ueber die ganze
   Aufnahme. Wichtig: der Speed-Sentinel **0x3FFF (=910 km/h)** wird als ungueltig
   maskiert, sonst zerstoert er jede Korrelation.
2. Ein Multi-Agenten-Lauf korrelierte je ID jedes Byte (einzeln und als 16-Bit-Wort,
   beide Endianness) gegen alle Referenzsignale (Pearson + lineare Regression),
   klassifizierte jedes Byte (konstant/Flag/Zaehler/Signal) und schlug
   Signaldefinitionen vor. Eine strenge Pruefrunde rechnete jeden Vorschlag
   unabhaengig nach (Schwelle |r| >= 0.7, im Zweifel verworfen).

## Bestaetigte / hochplausible Signale (in smart451.dbc)

| ID | Signal | Bytes | Beleg |
|---|---|---|---|
| 0x328 | VehicleSpeed_328 | b0..b1 BE | r=0.9996, MAE 0.29 km/h (selbst nachgeprueft) |
| 0x328 | WheelDist_A/B | b6, b7 | Wegzaehler mod256, r=0.998 vs Strecke |
| 0x212 | Speed_212 | b2..b3 BE | r=0.9964, MAE 1.3 km/h |
| 0x212 | PowerFlow_212 | b4..b5 BE | r=0.958 |
| 0x212 | AliveCounter / Checksum | b6 hi / b7 | 4bit-Counter ~24 Hz / Pruefbyte |
| 0x208 | WheelSpeed_A/B | b4..b5, b6..b7 BE | Vorderachse L/R, r=0.92, 0x3FFF=ungueltig |
| 0x270 | WheelPulse_A/B | b0, b1 | Wegimpulse ~21000/km, unwrapped r=1.0 |
| 0x270 | PowerFlow_270 | b4 | r=-0.92 (140=Nullpunkt) |
| 0x210 | TractionPower_210 | b2 | unsigned Motorleistung, r=0.81 vs Powerflow, 0xF9=Deckel |
| 0x210 | DrivetrainEngaged | b3 Bit6 | Antrieb eingelegt / nicht Park |
| 0x230 | DriveGearState | b0 LowNibble | Gang/Fahrzustand-Enum, r=0.95 vs Gear_raw |
| 0x230 | MessageCounter / CRC | b1 hi / b2 | Rolling-Counter + **CRC-8/SAE-J1850 (Poly 0x1D), 100% Treffer** |
| 0x300 | AliveToggle | b1 Bit7 (=b4 Bit7) | Alive-Bit, r=1.0 |
| 0x300 | StandstillEnum / MsgCounter | b1 Bit0-6 / b6 hi | Fahrzustand {8=fahrend,13=Stillstand} |

Confidence steht je Signal als Kommentar in `smart451.dbc` (HIGH/MED/LOW). LOW =
Deutung datengetrieben aber schwach belegt (z.B. 0x210 MaxPowerEvent nur 7 Frames,
0x300 CoarseSOC global instabil, evtl. Batterietemperatur; 0x208 Brake_hold).

## Bemerkenswert

- **Vier unabhaengige Geschwindigkeits-Kodierungen** (0x200, 0x212, 0x328, 0x208),
  je eigener Faktor: perfektes Kreuz-Validierungsnetz.
- 0x230 ist eine AUTOSAR-E2E-geschuetzte Botschaft (Nutzbyte + 4bit-Counter + CRC).

## Verworfen (Scheinkorrelationen, gehoeren NICHT in die DBC)

- 0x1E1 b3 ~ RealSOC (r=-0.77): reines Cross-Session-Drift-Artefakt.
- 0x0E0 b5 ~ Range: dito.
- 0x210 b3 ~ HV_voltage (r=0.80): b3 ist ein Binaerflag, faellt nur mit dem
  Spannungssack zusammen.
Falle allgemein: 0x3FFF (0x208) und 0xFF-High-Byte (0x328) sind Ungueltig-Sentinels,
vor der Regression maskieren.

## Tote Enden (nur Struktur/Status, kein Analogsignal)

- 0x672: im passiven Mitschnitt durchgehend 0x00, wahrscheinlich UDS/Diagnose-Response.
- 0x1E1, 0x0E0: Status-/Enum-/Flag-Frames.
- 0x119: reiner Heartbeat (4bit-Counter + Checksum).

## Noch offen / naechste Daten (v0.3)

1. Gezielte Aufnahme mit **starkem Bremsen und Hill-Hold** -> 0x208 b3 (Bremsdruck)
   und 0x210 b4 (Kickdown) einer echten Referenz zuordnen.
2. **Zuend-/Park-/Ladezyklen** -> Enum-Bytes von 0x1E1/0x0E0/0x308 und die in Fahrt
   konstanten b0/b1 von 0x210/0x212 deuten.
3. **Temperaturfahrten** -> 0x270 b3, 0x0E0 b1, 0x300 b7 validieren.
4. **Voll-Frame-Rate statt 5-Hz-Downsampling** -> Rolling-Counter und CRC-Polynome
   (0x212 b7, 0x328 b5) sauber bestaetigen.
5. **Kurven/Lenken** -> 0x328/0x270-Wegzaehler eindeutig links/rechts bzw. Achse
   zuordnen; 0x328 b2 (zentriert ~128, Verdacht Gier-/Querbeschleunigung) klaeren.
6. **Aktive UDS/AlfaOBD-Session** -> 0x672 und den 0x600er-Bereich aus dem Nulllast-
   Zustand holen.
7. 0x0C2 (Lenkung, letzter Kandidat) dekodieren.
