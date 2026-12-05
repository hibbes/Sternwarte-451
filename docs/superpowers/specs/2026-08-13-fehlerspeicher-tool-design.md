# Design-Spec: Fehlerspeicher-Tool (Sternwarte 451)

- Datum: 2026-08-13
- Status: Entwurf, Design freigegeben (User "passt")
- Teil von: Sternwarte-451

## Ziel

Ein offenes, ansprechendes Werkzeug, mit dem jeder smart-451-ED-Fahrer mit einem
OVMS den Fehlerspeicher seines Autos auslesen, dekodieren und verstehen kann,
ohne einen Werkstatt-Tester (Foxwell/Xentry) kaufen zu muessen. Der konkrete
Anlass (sporadischer RDKS-Systemfehler) ist bereits eingekreist (wahrscheinlich
Funkstoerung, siehe doc-Bezug), es geht jetzt um das dauerhafte, teilbare Werkzeug.

## Umfang

Zwei getrennte Lieferstuecke:
1. **GUI-App** (DIESES Spec): Tauri-2-Desktop-App, spricht per SSH mit dem OVMS.
2. **OVMS-Geraete-Plugin** (spaeteres, eigenes Spec): JS auf dem Geraet, gleiche
   Dekodier-Logik, ohne Laptop nutzbar.

Nicht-Ziele bzw. Abgrenzung:
- Kein Zugriff ueber Mobilfunk/Dexter-Server (nur lokales Netz).
- Die proprietaere **Xentry/DAS-Klartext-Datenbank wird NICHT kopiert oder
  mitgeliefert** (Lizenz/Urheberrecht). Das ist der einzige echte rechtliche
  Punkt. Genormte Code-Beschreibungen (eigener Text) und eine eigene,
  community-pflegbare Beschreibungs-Schicht sind dagegen ausdruecklich
  erwuenscht (siehe "Klartext-Strategie").
- Kein aktives Flashen/Codieren/Aktortest im Diagnose-Kern. Grund ist NICHT
  rechtlich, sondern Sicherheit und der herstellergeheime Security-Access
  (UDS 0x27): solche Eingriffe koennen ECUs bricken oder Aktoren unsicher
  schalten. Denkbar spaeter als klar abgesicherter, optionaler Expertenmodus.
  (Fehlerspeicher loeschen ist als milder aktiver Schritt mit Bestaetigung drin.)

## Stack und Ort

Tauri 2 + SvelteKit 2 + Svelte 5 + Vite 6 (wie ein anderes Projekt des Autors), Frontend
adapter-static. Neuer Unterordner `app/` im Sternwarte-451-Repo (spaeter leicht
in ein eigenes Repo auslagerbar). Toolchain (Node, Cargo) ist auf dem Entwicklungsrechner da.

## Optik

Basis-Stil "C" (clean, zeitlos, helle Karten, EIN Akzentton, freundliche Icons)
mit "Comic-Herz": eine Sprechblase ("dein smart spricht mit dir"), kraeftigere
Akzente und verspielte Mikrotexte. Validiertes Hauptlayout (Mockup im Browser
bestaetigt): Verbindungsleiste oben, Sprechblase, Aktionsleiste
(Auslesen/Suchen/Loeschen), Steuergeraete-Liste mit je einer Statuspille und
aufklappbaren Fehlern (Code + Status-Chips + Beschreibung), Fusszeile mit
Zusammenfassung.

Design-Regeln (Projektstandards): Fenster-Default 1600x1000; KEINE nativen
Dialoge (eigener Bestaetigungsdialog in Svelte); jede Farbvariable nur EINE
Rolle; keine Geviert-/Halbgeviertstriche in Texten.

## Architektur (Ansatz 1: Rust-Backend macht alles)

- **Svelte-Frontend**: reine Darstellung und Bedienung, ruft Tauri-Kommandos,
  rendert die strukturierten Ergebnisse.
- **Rust-Backend** (Tauri commands):
  - `test_connection(host, pw) -> ConnState`
  - `read_all() -> Vec<EcuReport>`  (iteriert die bekannten ECUs)
  - `read_dtcs(ecu) -> EcuReport`
  - `scan_ecus(range) -> Vec<FoundEcu>`
  - `clear_dtcs(ecu) -> ClearResult`  (nur nach ausdruecklicher UI-Bestaetigung)
  - Module: `ovms.rs` (SSH + obdii-Kommando senden, Rohantwort/Fehlercode),
    `dtc.rs` (Dekodierung, unit-testbar), `data.rs` (JSON-Tabellen laden).
- **Geteilte Daten** (JSON): `src-tauri/data/ecus.json`, `.../obd_codes.json`.
  Dieselben Tabellen nutzt spaeter das OVMS-Plugin.
- **Transport**: Rust ruft System-`ssh` mit den erprobten Legacy-Optionen
  (`-o HostKeyAlgorithms=+ssh-rsa -o PubkeyAcceptedAlgorithms=+ssh-rsa
  -o KexAlgorithms=+diffie-hellman-group14-sha1 -o StrictHostKeyChecking=no`),
  Passwort via sshpass/askpass. `ovms.rs` kapselt das so, dass spaeter ein
  natives Rust-SSH (russh) fuer plattformuebergreifende Weitergabe eintreten kann.

## OVMS-Kommandos (Quellcode-belegt)

- Basis: `obdii can1 request device <txid> <rxid> <hex>` (11-bit ISO-TP-Standard),
  Timeout erhoehbar mit `-t<ms>`, `-E` fuer 29-bit-Frames falls noetig.
- Fehlerspeicher lesen (alle DTCs): `1902FF` -> Antwort `59 02 <SAM>
  [DTC(3)+Status(1)] ...`; OVMS streift `59 02` ab und liefert ab `<SAM>`.
- Anzahl: `1901FF`. Unterstuetzte: `190A`. Nur bestaetigte: `190208`.
- Loeschen (alle Gruppen): `14FFFFFF` -> `54` (OVMS-Antwort leer bei Erfolg).
- Presence-Sonde fuer den Scan: `3E00` -> `7E00`.

## Fehlercode-Semantik (Quellcode-belegt)

- `0` = ok, Antwort gueltig.
- `0xFFFFFFFE` = TX-Failure = Bus inaktiv / Auto schlaeft / falscher Bus /
  Bitrate. UI: freundlicher Weck-Hinweis, KEIN "keine ECU".
- `0xFFFFFFFF` = Timeout = Frame ging raus und wurde geACKt, aber kein
  Steuergeraet auf dieser Adresse (normales leeres Scan-Ergebnis).
- `>0` = UDS-NRC (z.B. 0x11 serviceNotSupported, 0x12 subFunctionNotSupported,
  0x31 requestOutOfRange, 0x33 securityAccessDenied), im Klartext benennen.

## DTC-Dekodierung (3 Byte B1 B2 B3)

```
Buchstabe = ["P","C","B","U"][ (B1 >> 6) & 0x03 ]
Ziffer1   = (B1 >> 4) & 0x03
Ziffer2   =  B1 & 0x0F           (Hex-Ziffer)
Ziffer3   = (B2 >> 4) & 0x0F     (Hex-Ziffer)
Ziffer4   =  B2 & 0x0F           (Hex-Ziffer)
Code      = Buchstabe + Ziffer1 + Ziffer2 + Ziffer3 + Ziffer4
FailureTyp= B3   (angehaengt, z.B. "-08")
```

Beispiel `01 23 00` -> `P0123-00`. Statusbyte-Bits: 0 testFailed, 1
testFailedThisOperationCycle, 2 pendingDTC, 3 confirmedDTC, 4
testNotCompletedSinceLastClear, 5 testFailedSinceLastClear, 6
testNotCompletedThisOperationCycle, 7 warningIndicatorRequested. Anzeige mit der
StatusAvailabilityMask der Antwort UND-verknuepfen. Sentinel/leere Faelle robust
behandeln.

## Klartext-Strategie

Rohcode und Status zeigen wir IMMER. Die Bedeutung in drei Stufen:
1. **Genormte Codes** (SAE J2012 / ISO 15031, P0/U0 usw.) mit eigenen, kurzen
   deutschen Beschreibungen in `obd_codes.json`.
2. Eine eigene, **community-pflegbare Beschreibungstabelle** fuer haeufige
   smart-451-OEM-Codes (unser Text, legal, waechst mit der Zeit).
3. Fuer alles Uebrige ein ehrlicher Hinweis: Klartext nur in Xentry/DAS.

Die proprietaere Xentry-Datenbank wird nie kopiert oder mitgeliefert.

## ECU-Tabelle (Start, erweiterbar)

```
Batterie (BMS)     Icon 🔋   tx 0x7E7  rx 0x7EF
Antrieb (CEPC)     Icon ⚙️   tx 0x7E5  rx 0x7ED
Ladegeraet (NLG6)  Icon 🔌   tx 0x61A  rx 0x483
```

Per Scan gefundene Steuergeraete (z.B. RDKS N88/1, Adresse am 451 noch unbekannt)
lassen sich uebernehmen. Scan-Robustheit: da `device` die rxid braucht und
Daimler nicht immer rx = tx+8 nutzt, in einer spaeteren Iteration optional den
CAN-Log beim Senden mitschneiden, um die echte Antwort-ID abzulesen.

## UI-Zustaende

- Kein Zugang / erster Start -> Einstellungs-Dialog (Host, Modul-Passwort; lokal
  gespeichert, NIE ins Repo).
- Verbunden, keine Daten -> Startzustand mit Aktionsleiste.
- Lesen laeuft -> Fortschrittsanzeige.
- Ergebnis -> Steuergeraete-Liste mit Fehlern.
- Bus schlaeft (FFFFFFFE) -> Weck-Sprechblase "Ich schlafe noch, weck mich:
  laden oder Zuendung an".
- Lesefehler pro Steuergeraet einzeln anzeigen, der Rest laeuft weiter.
- Loeschen -> eigener Bestaetigungsdialog, danach `14FFFFFF`.

## Test

- Rust-Unit-Tests fuer `dtc.rs`: synthetische `59`-Antworten (bekannte DTC-Bytes
  -> erwarteter Code + Statusbits), komplett offline pruefbar.
- Live-Test am wachen Auto (laden/Zuendung): erst Batterie-Fehlerspeicher als
  garantierter Beweis, dann Scan nach N88/1.

## MVP und Iterationen

- **MVP**: Einstellungen (Host+Passwort), Fehler der bekannten Steuergeraete
  auslesen, dekodieren, im C-mit-Comic-Look anzeigen, mit genormten Klartexten.
- **Iterationen**: Scan/Discovery, Loeschen-mit-Bestaetigung, gefundene ECUs
  merken, natives SSH + Packaging fuer die Weitergabe.
- **Danach**: OVMS-Geraete-Plugin (eigenes Spec).

## Sicherheit

Modul-Passwort nur lokal (Tauri-Store/Config-Datei), nie ins Repo. Dumps und PII
(VIN steckt in CAN-Broadcast 0x560) sind nicht Teil dieses Tools.

## Referenzen

- `doc/uds_451.md` (ECU-Adressen, Services, Flow Control).
- OVMS-Quellcode: `vehicle_poller_isotp.cpp`, `vehicle_shell.cpp`,
  `vehicle_poller.h` (Kommando-Syntax, ISO-TP-Reassembly, Fehlercodes).
- RDKS-Modul = **N88/1** (Foxwell-Modulliste, smart-emotion Thread 6219); UDS-
  Adresse am 451 noch unbekannt, per Scan zu finden.
