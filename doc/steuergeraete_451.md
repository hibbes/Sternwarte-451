# Steuergeräte des smart 451 electric drive am Diagnosestecker

Zentrale Übersicht, Stand 26.09.2026. Alles in der Tabelle ist an einem smart fortwo 451
electric drive Cabrio (3. Generation, etwa 2014) über ein OVMS am OBD-Stecker **bestätigt**
(Antwort des Steuergeräts gesehen). Kandidaten, die noch nicht geantwortet haben, stehen getrennt
darunter.

Bus: CAN an OBD-Pin 6 (High) und 14 (Low), 500 kbit/s, 11-Bit-Kennungen, ISO-TP.
Befehl am OVMS: `obdii can1 request device <tx> <rx> <Anfrage hex>`.

## Die wichtigste Regel: Zündung an

Viele Steuergeräte, vor allem der Karosserie (SAM, ESP, Lenkung, RDKS), antworten **nur bei
eingeschalteter Zündung** (Klemme 15). Ein wacher Bus, zum Beispiel beim Laden, reicht nicht.
Frühere Suchläufe ohne Zündung haben diese Geräte deshalb für "nicht erreichbar" gehalten.
Fahrbereitschaft ("Ready") ist nicht nötig.

## Bestätigte Steuergeräte

| Steuergerät | Anfrage | Antwort | Protokoll | Teilenummer (1A87 bzw. 22F111) | Bedingung |
|---|---|---|---|---|---|
| Hochvolt-Batterie (BMS) | 0x7E7 | 0x7EF | UDS | | Bus wach |
| Antriebssteuerung (CEPC) | 0x7E5 | 0x7ED | UDS | | Bus wach |
| Inverter / Spannungswandler | 0x7E6 | 0x7EE | UDS | A 451 901 17 01 | Bus wach |
| Ladegerät (NLG6) | 0x61A | 0x483 | UDS | | Bus wach |
| Telematik KOM-1 | 0x75A | 0x4AB | UDS | A 242 901 09 00 | Bus wach |
| Crash-Hochvoltabschaltung (CSHV) | 0x62D | 0x62F | UDS | | Bus wach |
| Kombiinstrument | 0x782 | 0x783 | KWP2000 | A 451 900 44 02 | Bus wach |
| Wählhebel | 0x788 | 0x789 | KWP2000 | A 451 260 06 09 | Bus wach |
| Klimaregelung | 0x7A2 | 0x7A3 | KWP2000 | A 451 900 97 01 | Bus wach |
| Reifendruckkontrolle (RDKS, N88, Schrader) | 0x6B8 | 0x4F8 | KWP2000 | A 000 900 22 04 | **Zündung an** |
| SAM (Signalerfassungs- und Ansteuermodul) | 0x7A0 | 0x7A1 | KWP2000 | A 451 901 68 00 | **Zündung an** |
| ESP / ABS | 0x784 | 0x785 | KWP2000 | A 451 545 80 32 | **Zündung an** |
| Elektrische Lenkung (EPS) | 0x796 | 0x797 | KWP2000 | A 451 900 32 00 | **Zündung an** |
| Airbag / Rückhaltesysteme (N2/7), sehr wahrscheinlich | 0x7A4 | 0x7A5 | KWP2000 | A 451 901 25 01 | **Zündung an** |

"Bus wach" heißt: antwortete bei Zündung an und teilweise auch beim Laden. Im Zweifel die
Zündung einschalten.

## Bestätigte Dienste

| Zweck | UDS-Geräte | KWP2000-Geräte |
|---|---|---|
| Anwesenheit | `3E 00` → `7E 00` | `3E 01` → `7E` (auf `3E 00` kommt `7F 3E 12`, das Gerät lebt trotzdem) |
| Sitzung | (nicht nötig) | `10 81` → `50 81`; zum Löschen `10 92` → `50 92` |
| Fehlerspeicher lesen | `19 02 08` (nur bestätigte) | `18 02 FF 00` → `58 <Anzahl> [hi lo Status]…` |
| Fehlerspeicher löschen | `14 FF FF FF` → `54` | nach `10 92`: `14 FF 00` → `54 FF 00` |
| Zeitangaben zum Fehler | `19 06 <DTC 3 Byte> FF` | `17 <hi> <lo>` |
| Identifikation | `22 F1 11` | `1A 87` (Daimler-DCX-Identifikation mit Teilenummer) |

Bestätigt gelöscht und nachgelesen wurden am 26.09.2026: RDKS, Klima (KWP) sowie Ladegerät,
Telematik und CSHV (UDS).

SAM, ESP und Lenkung beantworteten am 26.09.2026 bei Zündung an `18 02 FF 00` und `1A 87`.
Den UDS-Dienst `19 02 08` lehnten sie ab: ESP und Lenkung mit NRC 0x11 (Dienst nicht
unterstützt), das SAM mit Code 0x80. Löschen ist bei diesen dreien noch nicht bestätigt.

## Fallstricke

- **`19 02 FF` ist kein Fehlerspeicher.** Es liefert auch Einträge mit Status 0x40/0x50 ("Test in
  diesem Zyklus nicht abgeschlossen"). Das sind keine Fehler. Echte Fehler tragen das Bit
  "bestätigt" (0x08), deshalb `19 02 08`.
- **Zeitangaben sind Kilometer, kein Datum.** Beide Protokolle liefern dasselbe Daimler-Schema:
  `[b0][km erstes Auftreten /16, 2 Byte][km letztes Auftreten /16, 2 Byte][Häufigkeit]
  [Fahrzyklen seit letztem Auftreten, 255 = gesättigt]`, beim RDKS zusätzlich die Sensor-ID. `19 04`
  (Snapshot) lehnen die geprüften Geräte ab.
- **Der OVMS-Poller ordnet manche Antworten nicht zu.** Er erwartet ein Echo des zweiten
  Anfragebytes. Bei `3E 01` (Antwort nur `7E`) und `17 xx xx` (Antwort `57 01 xx xx`) meldet er
  deshalb Zeitüberschreitung, obwohl das Gerät geantwortet hat. Lesbar per Mitschnitt mit eigener
  ISO-TP-Flusskontrolle (die Klima verlangt sie schneller als 300 ms).
- **OVMS schonen.** Eine neue SSH-Anmeldung alle paar Sekunden und schnelles Starten und Stoppen
  von CAN-Mitschnitten ließen das OVMS (Firmware 3.3.006) je einmal abstürzen. Befehle in einer
  Sitzung bündeln.
- **Scan-Ergebnisse ohne Zündung sind unvollständig.** 0x784 (ESP) und 0x6B8 (RDKS) galten im
  August als "Scan-Artefakte", sie sind echte Steuergeräte.
- **Gleicher Code, anderes Steuergerät.** Die Codelisten der Module überschneiden sich, die
  Bedeutung nicht: C1502 ist in der Lenkung die fehlende Botschaft 0x300 vom ESP, im ESP eine
  beschädigte Variantencodierung im RAM. Zwölf Codes stehen in den Listen von ESP und Lenkung
  zugleich. B1101 ist in der Klima der PTC-Temperatursensor, im Kombiinstrument der
  abgeschaltete CAN-C-Bus. Klartexte gelten deshalb nur je Modul (`ecu_codes.json`).

## Was sonst noch dazugehört

- **Verdeck (Cabrio)**: kein eigenes Steuergerät, das SAM steuert Faltdach, Heckverdeck und
  Heckscheibenheizung (Werkstatt-Einführung smart 451). Diagnose also über das SAM.
- **Fensterheber** und **Sitzheizung**: eigene kleine Steuergeräte ohne Busanschluss, über den
  OBD-Stecker nicht erreichbar.
- **Airbag**: braucht beim 451 weder K-Leitung noch Spezialstecker; am OBD-Stecker sind Pin 7 und 12
  nicht belegt (anders als beim smart 450/452). Die Zuordnung von 0x7A4 zum Airbag stützt sich auf
  die Teilenummernreihe 451 901 xx der Airbag-Steuergeräte und darauf, dass es das einzige noch
  fehlende diagnosefähige Gerät am CAN war. Airbag-Fehler nie leichtfertig löschen.
- Radio/Navi, Tempomat (in der Antriebssteuerung), Leuchtweite (von Hand): nicht diagnosefähig bzw.
  ohne eigenes Steuergerät.
- Abgesucht ohne Antwort (Zündung an, 26.09.2026): 0x780 bis 0x79E und 0x7A6 bis 0x7DC in
  Zweierschritten, jeweils Antwort auf tx + 1, sowie die globale Adresse 0x01C.

## Noch nicht bestätigt

| Kandidat | Anfrage / Antwort | Stand |
|---|---|---|
| Ladeanschluss-Gateway (PLGW) | 0x769 / 0x601 | aus Dimitrie78s OVMS-Fork; keine Antwort bei abgestecktem Ladekabel |
| Soundgenerator (Fußgängerwarnton, H4/16) | unbekannt | verbaut, antwortet aber nicht im abgesuchten Bereich; vermutlich nur am internen EV-Bus |

## Weiterführend

- [`uds_451.md`](uds_451.md): Messwerte (PIDs) von BMS, Antrieb und Ladegerät, Protokollmechanik.
- [`rdks_451.md`](rdks_451.md): Reifendruckkontrolle, Botschaft 0x2FF, Fehlercodes, Radzuordnung.
- `app/core/data/ecus.json`: die Steuergeräteliste der App (maschinenlesbar).
- Fehlercode-Klartexte für die 451-spezifischen Codes: eigene Kurztexte in
  `app/core/data/smart_codes.json` und, je Modul (RDKS, SAM, ESP, Lenkung, Kombiinstrument),
  `app/core/data/ecu_codes.json`.

Quellen der Adressen: eigene Suchläufe und Live-Tests mit dem OVMS (August und September 2026),
Dimitrie78/Open-Vehicle-Monitoring-System-3 (Tabelle `DTC_data[]`, Adressen von SAM, ESP, EPS,
CSHV, PLGW; ihre Modulnamen SAM_451, ESP8_451, EPS_451 und KI_451 sind zugleich die Abschnitte der
Fehlercodeliste, darüber gehören die Klartexte zu den Adressen), Daimler-Botschaftskatalog
W203 (Diagnosepaar des Reifendruckmoduls).
