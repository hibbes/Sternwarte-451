# Validierung der DBC an echten Fahrzeugdaten

Die `smart451.dbc` wurde gegen eine reale CAN-Momentaufnahme des Fahrzeugs
geprueft (RE-Mitschnitt einer Fahrt mit aktiver RDKS-Warnung). Werkzeug:
`tools/dbc_decode.py`.

## Ergebnis: 20 von 20 Botschaften vorhanden und plausibel

Bestaetigt (Auswahl):
- **Kilometerstand** stimmte mit dem unabhaengig per Diagnose ausgelesenen Wert ueberein.
- **HV-Spannung** rund 361 V, **12-V-Bordnetz** 13,7 V, beides plausibel.
- **RealSOC** und angezeigter **SOC** konsistent zueinander.
- **Reifendruck 0x2FF**: vorn zwei gueltige Werte, hinten beide 0xFF (ungueltig),
  genau passend zur aktiven Warnleuchte.
- **Gang** = Parken, **Zuendung** an, Geschwindigkeit 0 (Auto stand).
- **Sub-Byte-Felder (RealSOC, HV-Strom, Eco)** dekodieren korrekt -> die
  Motorola-Bitlagen der DBC sind an echten Daten bestaetigt.

## Noch zu pruefen
- `0x318 Throttle` (Byte 5) zeigte im Stand ~99 %, Byte-Deutung fraglich.
- `0x408 Temp_out` Skalierung am realen Verlauf gegenpruefen.
- `0x312 Powerflow` (im OVMS-Code nur Kommentar, Body leer) unbestaetigt.
- `0x512` Abfahrtszeit-Felder nur sinnvoll, wenn ein Timer gesetzt ist.
