# DBC-Ausbau: Kandidaten und Korrekturen (Konsolidierung ausstehend)

## Agent 1 (Fork-Broadcast + B250e-Quervergleich), 09.08.
Aus smart-ED-Forks NICHTS wesentlich Neues. Korrekturen/Notizen:
- 0x312 (Powerflow %): im Code (auch Upstream) BODY LEER, Formel nur Kommentar
  (d0d1-2000)*0.2. In DBC v0.1 drin -> als UNBESTAETIGT markieren.
- 0x236: Paddle recu up/down, ID existiert, nirgends dekodiert.
- 0x7a3: KEIN Broadcast, UDS-Antwort (Innenraumtemp 0,1C, Service 0x61/PID 0x12)
  -> in UDS-Tabelle, nicht Broadcast-DBC.
- 0x2FF, 0x3F2 Skalierung bestaetigt (2,5 kPa; d>>1 bzw *0.5).

## B250e-KANDIDATEN (anderes Auto, am 451-Dump verifizieren!) -> smart451_candidates.dbc
- 0x105: rpm=((d0&0x3F)<<8)+d1 ; throttle=d4/2.5 %
- 0x19F: speed=(((d0&0x0F)<<8)+d1)*0.1 km/h ; odo=(d5<<16+d6<<8+d7)*0.1 km
- 0x203: 4x Raddrehzahl ((dn&0x0F)<<8+dn1)*0.0603504 km/h (FL d0/1,FR d2/3,RL d4/5,RR d6/7)
- 0x205: 12V=d1*0.1 V
- 0x20B: cabinsetpoint=d0*0.1+10 C
- 0x33D: power=(d4-100)*1.32 kW (Reku auf -50 begrenzt)
- 0x34E: trip_start=(d0<<16+d1<<8+d2)*0.1 ; trip_reset=(d3..d5)*0.1 km
- 0x34F: consumption=(d0&0x07)*256+d1 ; range=(d6&0x07)*256+d7 km
- 0x3eb: instant consumption=(d0*256+d1)*0.1 Wh/km (d0<255)

## Noch offen: Agent 2 (UDS-Poller), 3 (ED_BMSdiag), 4 (Inventar)

## Agent 4 (Inventar), 09.08.
- KEINE oeffentliche 451-DBC existiert (opendbc=nur E350-Template, CanZE=nur Renault,
  ED4scan=453). Bestaetigt: wir bauen sie selbst.
- ED_BMSdiag = DIE 451-ED-UDS-Quelle (deckt sich mit uds_451.md).
- CanZE-Schema als Organisationsvorlage fuer eine eigene DB: pro Fahrzeug CSVs
  _Ecus/_Frames/_Fields/_Dtcs/_Tests. Gutes Muster fuer die AlfaOBD-Richtung.

## Benzin-451-KANDIDATEN (Hackaday #19931 / CarDataLogger, ANDERE Antriebsart!)
Nur am ELEKTRO-451 verifizieren, Skalierung kann abweichen:
- 0x0C2: Lenkwinkel + Beschleunigung (Bytes 2,3,4)
- 0x208: Bremspedal + Radsensor
- 0x212: Motordrehzahl (Bytes 2-3)
- 0x23A: Geschwindigkeit (Bytes 0-1, /17)  [Elektro nutzt 0x200 /18 -> ID unterschiedlich]
- 0x418: Gang (Byte0 enum)  [schon in DBC v0.1 via smarted]
- 0x423: Zuendung/Blinker/Tueren/Licht  [schon in DBC v0.1]
