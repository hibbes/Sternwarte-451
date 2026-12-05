# Sternwarte 451ED

Ein offenes Werkzeug, mit dem Fahrerinnen und Fahrer eines smart fortwo 451 electric drive
den Fehlerspeicher ihres Autos über ein OVMS auslesen, dekodieren und im Klartext verstehen
können, ohne einen Werkstatt-Tester (Foxwell, Xentry) kaufen zu müssen.

Die App heißt Sternwarte 451ED und ist Teil des Projekts Sternwarte-451. Anlass war ein
sporadischer RDKS-Fehler (Reifendrucküberwachung), das Werkzeug ist aber als dauerhaftes,
teilbares Diagnosemittel gedacht.

## Was es tut

- Verbindet sich im lokalen Netz per SSH mit dem OVMS am Auto.
- Ein Dashboard unter der Sprechblase zeigt Ladestand (groß der Wert der Anzeige, klein der
  echte Ladestand des BMS), Gesundheit (SOH, eine Schätzung des Batteriesteuergeräts) und
  Gesamtkilometer. Die Werte liest der Verbindungstest beim Start in derselben Sitzung mit,
  "Aktualisieren" im Dashboard liest sie neu. Beide lesen nur sechs Metriken (`v.b.soc`,
  `xse.v.b.real.soc`, `v.b.soh`, `v.p.odometer`, `v.e.on`, `v.c.charging`) und senden nichts
  auf den CAN-Bus. Meldet das OVMS den Kilometerstand in Meilen, rechnet die App in km um.
  Unter den Kacheln steht, wie frisch die Werte sind: "aktuell" bei eingeschalteter Zündung
  oder beim Laden, sonst "Stand der letzten Abfrage, Auto schläft". Liest "HV-Akku" die
  Zellwerte, übernimmt das Dashboard Ladestand und SOH daraus, ohne eigene Sitzung. Fehlt ein
  Wert oder kam keine Antwort, steht "kein Wert". Scheitert "Aktualisieren", leert das
  Dashboard die Kacheln und sagt in einer Zeile, warum, etwa "Fahrzeugstatus nicht gelesen:
  Name nicht auflösbar." Scheitert eine spätere Sitzung, während das Dashboard noch Werte
  einer früheren zeigt, steht dort "älterer Stand, das OVMS hat zuletzt nicht geantwortet".
- Ehrliche Anzeige: Die Sprechblase sagt "Alles sauber, kein Eintrag." nur, wenn alle
  Steuergeräte geantwortet haben und keines einen Fehler meldet. Haben welche nicht
  geantwortet, nennt sie deren Zahl, etwa "Kein Fehler gefunden, aber 3 Steuergeräte haben
  nicht geantwortet.", bei schlafendem Bus mit dem Hinweis, die Zündung einzuschalten.
  Scheitert die Sitzung für alle Karten, sagt sie "Ich erreiche das OVMS nicht." Die
  Verbindungsleiste zeigt "verbunden" nur, solange die jüngste Sitzung eine Antwort des OVMS
  brachte: Verbindungstest, "Aktualisieren", eine Karte mit Antwort, Reifendruck oder HV-Akku
  mit Antwort. Scheitert eine spätere Sitzung (etwa "Fehler auslesen" nach einem
  Netzwechsel), steht sie wieder auf nicht erreichbar, auch wenn ältere Karten noch zu sehen
  sind. Dann nennt sie den Grund, etwa "OVMS nicht erreichbar: Name nicht auflösbar
  (ovms.local)". Die Gründe ordnet die App aus der Fehlermeldung von ssh ein: Name nicht
  auflösbar, keine Antwort im Netz (Zeitüberschreitung der Verbindung, keine Route, Netz
  nicht erreichbar), Gerät lehnt SSH ab (Verbindung abgewiesen: SSH am OVMS aus oder eine
  Adresse, die einem anderen Gerät gehört), Anmeldung abgelehnt (falsches Passwort),
  Zeitüberschreitung der App, ssh oder sshpass fehlt. Ohne bekannte Ursache, auch bei
  geändertem Host-Schlüssel des OVMS (Werksreset, neues Modul), nennt sie keinen Grund. Die
  Zeile von ssh steht immer im Tooltip der Leiste und im Einstellungsdialog unter dem
  Ergebnis, das Screenreader ansagen.
- Fragt die vierzehn bekannten Steuergeräte ab (unter anderem Hochvolt-Batterie, Antrieb,
  Ladegerät, Klima, Reifendruckkontrolle, SAM, ESP/ABS, Lenkung und, sehr wahrscheinlich,
  das Airbag-Steuergerät) und liest deren
  Fehlerspeicher (UDS-Dienst 0x19, bei älteren Modulen KWP2000-Dienst 0x18).
- Dekodiert die Fehlercodes (DTC) nach ISO 15031 / SAE J2012, zeigt die Status-Bits
  (bestätigt, sporadisch, Warnlampe) und, wo hinterlegt, einen kurzen deutschen Klartext.
  Derselbe Code bedeutet in verschiedenen Steuergeräten Verschiedenes (C1502 ist in der
  Lenkung eine fehlende ESP-Botschaft, im ESP eine beschädigte Variantencodierung).
  Module mit eigener Tabelle (RDKS, SAM, ESP/ABS, Lenkung, Kombiinstrument) zeigen deshalb nur ihre
  eigenen Texte; fehlt ein Code dort, steht "Herstellerspezifisch, Bedeutung für dieses
  Steuergerät nicht hinterlegt." statt eines Textes aus einem anderen Modul.
- Beim RDKS zusätzlich die eingelernten Sensor-IDs.
- Auf Knopfdruck ("Reifendruck") eine Karte mit dem Zustand der Reifendruckkontrolle und dem
  Druck je Rad in bar. Die App liest dafür in einer SSH-Sitzung den letzten Frame der
  RDKS-Botschaft 0x2FF (`re list can1/2ff`) und die Metriken `v.t.pressure`, `v.t.alert`
  und `v.e.on`. "aktuell" steht nur an einem Rad, das im letzten Frame gültig ist, während
  die Zündung an ist. Sonst zeigt die Karte den letzten bekannten Wert aus `v.t.pressure`
  (vom Plugin, echte Messwerte). "noch kein Signal" steht nur an einem Rad, das der
  aktuelle Frame als fehlend meldet; ohne aktuellen Frame und ohne letzten Wert steht
  "kein gespeicherter Wert". Den Rohframe zeigt ein Tooltip an der Zustandszeile. Unter
  den Rädern steht immer: "Die Anzeige ersetzt nicht die Reifendruckkontrolle des
  Fahrzeugs. Maßgeblich ist die Warnlampe im Kombiinstrument." Derselbe Satz steht im Kopf
  des Plugins `tpms451.js`.
- Auf Knopfdruck ("Ladevorgänge") eine Karte mit den vom Plugin `ladelog451.js` aufgezeichneten
  Ladevorgängen. Die App holt die Dateien in einer SSH-Sitzung, speichert sie lokal und räumt
  danach die SD-Karte auf (nur bei lokaler Kopie gleichen Namens ohne Leseprobleme und mit
  Zeilenende, passender Größe laut Anzeige des OVMS und abgeschlossener oder von einer jüngeren
  abgelöster Datei; ist die Kopie größer als angezeigt, bleibt die Datei und die Karte meldet
  es). Netzseite und Wirkungsgrad gibt es bei diesem Auto nicht.
- Auf Knopfdruck ("HV-Akku") eine Karte "Hochvoltakku" mit den Zellwerten des
  Hochvoltakkus, direkt unter der Reifendruck-Karte. Die App liest dafür in einer SSH-Sitzung
  nur Metriken, die das OVMS vom Batteriesteuergerät (BMS) vorhält: `metrics list v.b.` (das
  liefert auch alle `xse.v.b.*`), dazu `v.e.on`, `v.c.charging` und `m.monotonic`. Die Karte
  zeigt Ladestand (Anzeige und echt), Gesundheit (SOH, eine Schätzung des BMS aus der
  schwächsten Zelle), die mittlere Zellspannung mit tiefster und höchster Zellspannung der
  letzten Messung und Spreizung in mV, Temperatur der letzten Messung, mittlere Kapazität je
  Zelle in Ah und wie lange die letzte Kapazitätsmessung her ist. Diese Tage meldet das BMS
  bei der Abfrage; schläft das Auto, gelten sie für den Zeitpunkt der letzten Abfrage, und die
  Karte sagt das dazu. Ein Balkendiagramm zeigt je Zelle (93 Zellen) die Abweichung vom Mittel,
  umschaltbar zwischen Spannung (mV) und Kapazität (%). Hervorgehoben sind Zellen mit
  Warnstufe des OVMS (`v.b.c.voltage.alert`) und die drei schwächsten nach Kapazität; sie
  stehen mit allen Werten auch in der Liste "Auffällige Zellen". Das BMS meldet die Kapazität
  in Stufen, gleiche Werte sind häufig: Bei Gleichstand entscheidet die kleinste Kapazität
  seit dem Neustart des OVMS, und Liste, Tooltip und Legende nennen die Zellen mit derselben
  Kapazität. Trägt eine der schwächsten Zellen eine Warnstufe, zeigt ihr Balken deren Farbe,
  und die Legende nennt die Zelle. Darunter die neun Temperaturfühler und, aufklappbar, eine
  Tabelle aller Zellen. Die Pille im Kopf sagt, ob die Werte aktuell sind (Zündung an, Laden
  oder Hochvolt aktiv) oder der letzte Stand, weil das Auto schläft. Tiefst- und Höchstwerte
  je Zelle und je Fühler, größte Abweichung und Warnstufe setzt die Firmware nur beim
  Neustart des OVMS, mit `bms reset` oder über die OVMS-Weboberfläche zurück, die kleinste
  Kapazität je Zelle nur beim Neustart (`bms reset` und die Weboberfläche rufen die
  allgemeine Funktion aus `vehicle_bms.cpp` auf, die die Kapazitäten des smart-ED-Moduls
  nicht kennt). Die Karte nennt deshalb die Zeit seit dem Start des OVMS als längstmögliche
  Spanne; ein Zurücksetzen von Hand ist nicht erkennbar. Unter der Karte steht immer: "Die
  Werte meldet das Batteriesteuergerät über das OVMS. Sie ersetzen keine Prüfung des Akkus
  in einer Fachwerkstatt mit Hochvolt-Qualifikation."
- Auf Knopfdruck je Karte ("Zeitangaben lesen") die Zeitangaben der Fehler: wie oft ein
  Fehler auftrat, bei welchem Kilometerstand zuerst und zuletzt (auf 16 km genau) und vor
  wie vielen Fahrzyklen. Datum und Uhrzeit speichern die Steuergeräte nicht. Das geht bei
  UDS-Modulen über den normalen Diagnoseweg (`19 06`). Bei KWP-Modulen (Kombi,
  Schalthebel, Klima, RDKS, SAM, ESP/ABS, Lenkung, Airbag) ist der Knopf vorübergehend
  gesperrt und sagt warum: Dort liefe es nur über einen experimentellen Mitschnitt, und
  der ist abgeschaltet (siehe unten).
- Rohcode und Status werden immer angezeigt, auch wenn kein Klartext hinterlegt ist. Eine
  fehlende Beschreibung verschlechtert also nie das Ergebnis.

## Voraussetzungen

- Ein OVMS (v3.x) am Auto, im selben lokalen Netz erreichbar, und das Modul-Passwort.
- Am OVMS die Einstellung `xse canwrite`: `config set xse canwrite yes` in der
  OVMS-Konsole. Das smart-ED-Fahrzeugmodul der OVMS-Firmware startet den CAN-Bus nur
  hörend und sendet erst mit dieser Einstellung (`vehicle_smarted.cpp`). Die App braucht
  das schon zum Lesen, denn jede Diagnoseanfrage ist eine Botschaft auf dem Bus; ohne sie
  bekommt sie keine Antworten. Die Einstellung gibt zugleich die eigenen Schreibbefehle des
  OVMS frei. Der Schalter "CAN-Write" der App ist davon unabhängig: Er gibt nur das Löschen
  in der App frei.
- Auf dem Rechner: `ssh` und `sshpass` (der Transport ruft System-SSH mit den nötigen
  Legacy-Optionen auf).
- Unter Linux braucht die Namensauflösung von `.local`-Namen (etwa `ovms.local`) nss-mdns
  (Avahi mit nss-mdns, Eintrag `mdns_minimal` in der Zeile `hosts:` von
  `/etc/nsswitch.conf`). Ohne nss-mdns die Adresse des OVMS eintragen. macOS löst
  `.local`-Namen selbst auf.
- Zum Auslesen muss das Auto **wach** sein (Zündung an oder am Laden). Schläft der Bus,
  meldet die App ehrlich "schläft" statt "kein Fehler". SAM, ESP/ABS, Lenkung, RDKS und
  Airbag antworten nur bei eingeschalteter Zündung; ohne sie zeigt ihre Karte "keine Antwort"
  und einen Hinweis. Die Zellwerte des Hochvoltakkus zeigt die App auch bei schlafendem Auto,
  dann als letzten bekannten Stand. Beurteilen nur mit eingeschalteter Zündung: Beim Laden
  ohne Zündung bekam das OVMS am 05.12.2026 keine frischen Zellwerte vom Akku (die
  Anfrage `22 02 08` an das BMS lief in die Zeitüberschreitung), die Karte zeigte also einen
  älteren Stand.
- Für die Reifendruck-Karte das Plugin `ovms-plugin/tpms451.js` auf dem OVMS. Es startet
  das RE-Werkzeug, das den letzten 0x2FF-Frame vorhält, und führt den letzten bekannten
  Druck in `v.t.pressure`. Ohne Plugin meldet die Karte bei eingeschalteter Zündung "keine
  RDKS-Botschaft empfangen (Plugin tpms451 geladen?)"; bei ausgeschalteter Zündung steht
  dort der Zündzustand, und die Räder zeigen "kein gespeicherter Wert".

## Benutzung

1. App starten. Beim ersten Start steht vor allem anderen der Hinweis "Bevor es losgeht"
   (privates Hobbyprojekt ohne Gewähr, nur am stehenden Fahrzeug, Löschen und seine Folgen,
   Reifendruck, Hochvolt). Erst nach "Verstanden" lädt die App die Zugangsdaten und spricht
   das OVMS an; "Beenden" schließt sie, ohne eine Verbindung aufzubauen. Die bestätigte
   Version des Hinweises steht in `notice.json` neben `conn.json`. Ändert sich der Text,
   bekommt er eine neue Version und erscheint einmal neu (`src/lib/notice.ts`).
2. Einstellungen öffnen, Host eintragen (Name oder Adresse des OVMS im lokalen Netz, etwa
   `ovms.local`; eine Voreinstellung gibt es nicht) und das Modul-Passwort. Ohne Host oder
   Passwort öffnet jeder Knopf, der das OVMS anspricht, diesen Dialog. "Verbinden" prüft
   die Verbindung mit der Status-Sitzung des Dashboards: nur Metriken, kein CAN-Senden, also
   auch bei schlafendem Bus verlässlich. Scheitert sie, steht der Grund im Klartext darunter,
   etwa "Keine Verbindung: Anmeldung abgelehnt (ovms.local). Modul-Passwort prüfen.", bei
   einem nicht auflösbaren `.local`-Namen mit dem Hinweis auf nss-mdns, dazu die erste
   Fehlerzeile von ssh. Darunter, im Abschnitt "Dein smart",
   das eigene Auto einstellen: Farbe des Tridion (Schwarz, Silber, Weiß oder frei),
   Karosseriefarbe (Schwarz, Weiß, Silber, Rot, Blau, Gelb, Grün, Orange, Grau matt oder
   frei) und Cabrio (Stoffverdeck) oder Coupé (Glasdach). Eine Vorschau zeigt das Auto, jede
   Wahl gilt sofort und steht in `vehicle.json` neben `conn.json`, ohne das OVMS
   anzusprechen. Der freie Farbwähler (Farbton, Sättigung, Helligkeit, Farbwert als
   `#rrggbb`) liegt im Fenster, nicht in einem Systemdialog. Ist die Datei nicht lesbar,
   gilt die Voreinstellung: Tridion Silber, Karosserie Schwarz, Cabrio.
3. "Fehler auslesen" fragt die Steuergeräte ab und zeigt je eine Karte mit Statuspille und
   den gefundenen Fehlern (Code, Status-Chips, Beschreibung).

Solange eine Abfrage läuft (Fehler auslesen, Zeitangaben, Löschen, Reifendruck, Zellwerte,
Fahrzeugstatus, Verbindungstest), fährt oben in der Mitte der eigene smart in den Farben aus den
Einstellungen über eine Straße. Daneben steht, was gerade passiert, zum Beispiel "Lese
Steuergeräte …", und ein Sekundenzähler. Bei schmalem Fenster steht die Anzeige unten. Mit
der Systemeinstellung "Bewegung reduzieren" bleibt das Auto stehen, nur der Zähler läuft.

Das Modul-Passwort wird nur lokal gespeichert (App-Konfigurationsverzeichnis, `conn.json`),
niemals im Repository. `conn.json` enthält nur Host und Passwort; Starthinweis und eigenes
Auto stehen in eigenen Dateien daneben (`notice.json`, `vehicle.json`).

Die smart-Zeichnung (Seitenansicht des 451, Front rechts) entsteht mit
`app/design/gen_smart451.py`; `src/lib/smart451.ts` übernimmt ihre Pfade, und ein Test
prüft, dass beide übereinstimmen.

## Aufbau

- `app/core/` (Rust, ohne GUI-Abhängigkeiten): die pure Logik, unit-getestet.
  - `dtc.rs` (DTC- und Status-Dekodierung), `ovms.rs` (SSH-Transport und Antwort-Parsing),
    `data.rs` (Steuergeräte- und Code-Tabellen), `times.rs` (Zeitangaben je Fehler, UDS
    und KWP), `capture.rs` (experimenteller Mitschnitt-Weg für KWP, derzeit abgeschaltet), `rdks.rs`
    (Reifendruckkontrolle: Sensor-IDs, Sensorfeld in den Zeitangaben, Botschaft 0x2FF
    und Reifendruck-Karte), `cells.rs` (Zellwerte des Hochvoltakkus: Metriken der
    Sitzung deuten, Einheiten abschneiden, Kapazität in Ah, Frische der Werte), `status.rs`
    (Fahrzeugstatus für Dashboard und Verbindungstest: Metriken deuten, Meilen in km,
    Fehlermeldungen von ssh einordnen).
- `app/src/` (SvelteKit 2 / Svelte 5): die Oberfläche.
- `app/src-tauri/` (Tauri 2): die Desktop-Hülle, registriert die Kommandos `read_all`,
  `read_times`, `test_connection` und `vehicle_status` (beide liefern den Fahrzeugstatus der
  Status-Sitzung), `tyre_pressures`, `cell_values` (Zellwerte des Hochvoltakkus),
  `clear_dtc`, `clear_all`, `load_config`, `save_config`, `load_notice`, `save_notice`
  (Starthinweis), `load_vehicle`, `save_vehicle` (eigenes Auto) und `quit_app`.
- Geteilte Daten: `app/core/data/ecus.json`, `app/core/data/obd_codes.json`,
  `app/core/data/smart_codes.json` und `app/core/data/ecu_codes.json` (Klartexte je
  Modul, Schlüssel = `key` aus `ecus.json`). Dieselben Tabellen kann später ein
  OVMS-Geräte-Plugin nutzen.

## Bauen

Toolchain: Node und Rust. Unter Linux zusätzlich `webkit2gtk-4.1` (Abhängigkeit von Tauri),
macOS bringt WebKit selbst mit. Erprobt ist Linux, unter macOS nur die erste Fassung
(13.08.2026); mehr in [„Was du brauchst“](../README.md#was-du-brauchst).

```
cd app
npm install
npm run tauri build    # Release-App bauen (empfohlen)

# Debug-Schnelltest ohne Buendelung:
cd app && npm run build && cd src-tauri && cargo build
./target/debug/sternwarte-451-fehlerspeicher
```

Nur den Kern testen (ohne WebKit, sehr schnell):

```
cd app/core
cargo test
```

Ablauf der Tauri-Kommandos (mit einer OVMS-Attrappe, baut aber gegen WebKit) und die
Anzeige-Helfer der Oberfläche (Node ab 23.6, ohne Zusatzpakete):

```
cd app/src-tauri && cargo test
cd app && npm test
```

Die gebaute Oberfläche im Zusammenspiel (Sperren, Ladeanzeige, Fehlermeldungen, Ansage für
Screenreader) prüft ein Test in einem headless Chrome mit einer Tauri-Attrappe statt des OVMS.
Er braucht ein installiertes Chrome oder Chromium (sonst übersprungen, Pfad per `CHROME`) und
den Build vorher:

```
cd app && npm run build && npm run test:ui
```

## Umfang und Grenzen

- **Ab Werk nur lesen.** Den Fehlerspeicher löschen (Dienst 0x14) kann die App,
  aber nur nach Umlegen des Kippschalters "Nur-Lesen / CAN-Write" rechts in der
  Knopfleiste und mit einer Rückfrage je Löschvorgang. Der Schalter ist per Tastatur
  bedienbar (Leertaste, Enter) und steht eingeschaltet in Warnfarbe. Er fragt beim
  Einschalten nach (Schreibzugriff, nur am stehenden Fahrzeug), schaltet ohne Rückfrage
  aus, wird nie gespeichert und steht bei jedem Start auf Nur-Lesen. Solange er auf
  Nur-Lesen steht, zeigt jede Karte mit Fehlern den Hinweis "Löschen: oben den Schalter
  CAN-Write einschalten." (der Airbag nicht, er ist nur lesend). Mit CAN-Write hat jede
  löschbare Karte ihren Knopf "Fehler löschen", und im Dashboard steht "Alle Fehler
  löschen" mit dem Umfang, etwa "6 Fehler in 4 Modulen".
  Alle Rückfragen erscheinen im App-Fenster (keine Systemdialoge), "Abbrechen" hat den
  Fokus, Escape bricht ab. Ein Doppelklick bestätigt keine Rückfrage, auch kein Klick
  in der ersten halben Sekunde nach dem Öffnen; in der zweiten Rückfrage steht
  "Abbrechen" dort, wo in der ersten "Ja, löschen" stand. Die Löschrückfrage sagt, was
  verloren geht: Löschen behebt keinen Fehler, und Kilometerstand, Häufigkeit und
  Zeitangaben für die Werkstatt sind danach weg (vorher speichert die App einen Befund).
- **Sicherheitsrelevante Module nur einzeln.** Hochvolt-Batterie (BMS),
  Crash-Hochvoltabschaltung (CSHV), ESP/ABS und elektrische Lenkung (EPS) tragen in
  `ecus.json` `"safety": true`. Ihr Fehlerspeicher lässt sich nur einzeln und nach einer
  zweiten, eigenen Rückfrage löschen; auch das Backend (`clear_dtc`) lehnt ohne diese
  Bestätigung ab. "Alle Fehler löschen" überspringt sie und nennt sie in der Meldung, und
  `clear_all` lehnt sie ebenfalls ab.
- **Befund vor jedem Löschen.** Bevor die App ein Modul löscht, speichert sie einen Befund
  als JSON-Datei im App-Datenverzeichnis, Unterordner `befunde/` (unter Linux
  `~/.local/share/de.sternwarte451.fehlerspeicher/befunde/`), Name
  `<Zeitstempel UTC>_<Gerät>.json`. Er enthält Zeit, Gerät, Adressen, Protokoll, die
  Rohantwort der Fehlerabfrage, je Fehler Code, Daimler-Code, Klartext und Status (roh
  und gedeutet) und die Zeitangaben, soweit sie in der App gelesen wurden, beim RDKS die
  Sensor-IDs. Rohantwort, Sensor-IDs und Zeit stammen aus der Löschsitzung selbst, gelesen
  unmittelbar vor dem Löschbefehl; der Befund zeigt also genau den Stand, der gelöscht
  wird. Codes, Texte und Status dekodiert das Backend selbst aus dieser Rohantwort. Kann
  die Datei nicht geschrieben werden, löscht die App nicht. Die Meldung nach dem Löschen
  nennt den Pfad.
- **Airbag nur lesen.** Das Modul 0x7A4/0x7A5 ("Airbag / Rückhaltesysteme", sehr
  wahrscheinlich, siehe `doc/steuergeraete_451.md`) trägt `"read_only": true`: Die App
  liest seinen Fehlerspeicher, zeigt aber keinen Löschknopf, `clear_dtc` lehnt ab, und
  "Alle Fehler löschen" überspringt es.
- **Kein Flashen, Codieren oder Aktortest.** Grund ist Sicherheit und der herstellergeheime
  Security-Access (UDS 0x27), solche Eingriffe können Steuergeräte unbrauchbar machen oder
  Aktoren unsicher schalten.
- **Keine proprietären Klartexte.** Die Xentry/DAS-Datenbank wird nie kopiert oder
  mitgeliefert. Genormte Codes bekommen einen eigenen, kurzen deutschen Text, die Tabelle
  ist community-pflegbar.

## Sicherheit und Datenschutz

- Nur lokales Netz, kein Mobilfunk und kein Dexter-Server.
- Modul-Passwort nur lokal. Es geht per Umgebungsvariable an `sshpass`, nicht über die
  Kommandozeile. Die Fahrzeug-Identifikation (VIN) ist nicht Teil dieses Werkzeugs.
- Nie mehrere SSH-Sitzungen parallel: Solange eine Abfrage läuft (auch Reifendruck, Zellwerte,
  Fahrzeugstatus und Verbindungstest), sind die anderen Knöpfe gesperrt. Jeder Knopfdruck
  braucht genau eine Sitzung, auch "Alle Fehler löschen". "Fehler auslesen" schickt alle
  Anfragen als Befehlsliste in einer Sitzung (je UDS-Modul `19 02 08`, je KWP-Modul `10 81` und
  `18 02 FF 00`, beim RDKS dazu `21 01`) und ordnet die Antworten über ihre Kopfzeile
  (`<tx>[<rx>] <Anfrage>:`) den Modulen zu. Die Zeitgrenze einer Sitzung wächst mit der
  Zahl der Befehle. "Zeitangaben lesen" liest die Fehler nicht neu, die Karte behält ihre
  Fehlerliste.
- **Löschen in einer Sitzung, nur am stehenden Fahrzeug und nur, was die Karte zeigt.**
  "Fehler löschen" (ein Modul, `clear_dtc`) und "Alle Fehler löschen" (alle löschbaren
  Module, `clear_all`) laufen gleich ab, jeweils in EINER Sitzung:
  1. Geschwindigkeit lesen (`metrics list v.p.speed`). Weiter nur, wenn die Zeile da ist
     und 0 zeigt (mit Einheit, etwa `0km/h`).
  2. Den Fehlerspeicher jedes Moduls neu lesen wie "Fehler auslesen", dann noch einmal die
     Geschwindigkeit. Zeigt sie jetzt nicht mehr 0, wird nichts gelöscht.
  3. Je Modul entscheiden: Kam keine Fehlerliste, oder steht darin ein Eintrag, den die
     Karte nicht zeigt (seit dem Auslesen neu), bleibt dieses Modul ungelöscht; bei einem
     neuen Eintrag zeigt die Karte danach den neuen Stand. Sonst speichert die App den
     Befund aus dieser frischen Antwort. Scheitert das Speichern, geht gar nichts raus.
  4. Erst dann je Modul Sitzungswechsel (`10 92`, nur KWP), Löschbefehl und Nachlesen.

  Fährt das Auto, ist der Wert leer oder nicht deutbar, oder kommt eine der beiden Zeilen
  nicht (die erste binnen 20 s), endet die Sitzung mit `exit`, ohne dass ein Löschbefehl
  ans Modul geht; die App meldet "Nur am stehenden Fahrzeug". Sicherheitsrelevante und
  Nur-Lese-Module lehnt `clear_all` selbst ab.
- Die Reifendruck-Karte liest nur, was das OVMS schon vorhält: den letzten 0x2FF-Frame im
  Speicher des RE-Werkzeugs und drei Metriken. Sie sendet nichts auf den Bus und startet
  keinen Mitschnitt.
- Die Karte "Hochvoltakku" liest ebenfalls nur, was das OVMS schon vorhält: die Metriken
  unter `v.b.` (auch `xse.v.b.*`), `v.e.on`, `v.c.charging` und `m.monotonic`. Sie sendet
  nichts auf den Bus. `metrics list xse` fragt sie nie ab, denn dort steht unter
  `xse.mybms.batt.vin` die Fahrzeug-Identnummer; die Rohausgabe der Sitzung reicht das
  Backend nicht an die Oberfläche weiter.
- Verbindungstest und Fahrzeugstatus (Dashboard) lesen in einer Sitzung nur sechs Metriken
  mit `metrics list` (Ladestand, echter Ladestand, SOH, Kilometerstand, Zündung, Laden). Sie
  senden nichts auf den Bus, auch nicht an das BMS.
- **Rohe CAN-Frames und Mitschnitte: derzeit keine.** Der einzige Weg, der sie nutzte,
  ist vorübergehend abgeschaltet: die Zeitangaben der KWP-Module. Am 26.09.2026 ließ er das
  OVMS zweimal neu starten: einmal durch einen Absturz im CAN-Logger der Firmware 3.3.006
  (Starten und Stoppen des Mitschnitts), einmal durch den Watchdog des Skript-Tasks ("OVMS
  DukTape"), ausgelöst vom Skriptmuster `script eval` über SSH mit der Ausgabe von
  `OvmsCommand.Exec` plus `print`. Folgen für das Auto wurden dabei nicht beobachtet,
  garantiert ist das nicht.
  Bis zu einem sicheren Umbau und einem Test am Auto ist der Knopf "Zeitangaben lesen" bei
  KWP-Modulen gesperrt, und `read_times` lehnt `experimental` für KWP ab, ohne das OVMS
  anzusprechen (Schalter `KWP_CAPTURE_ENABLED` in `src-tauri/src/commands.rs`). Die
  UDS-Zeitangaben (`19 06` über den normalen Diagnoseweg) bleiben.
  Der Code bleibt für den Umbau erhalten. So arbeitet der Weg: Die Antwort auf `17 hi lo`
  verwirft der Diagnoseweg des OVMS, deshalb sendet das OVMS je Fehler eine Lese-Anfrage
  (`03 17 hi lo`) und dreimal die ISO-TP-Flusskontrolle (`30 00 00`) roh an das Modul und
  schneidet dessen beide Adressen in eine Temp-Datei auf seiner SD-Karte mit
  (`/sd/n88.crtd`), nur wenn das Modul vorher auf die Fehlerabfrage antwortet. Der Ablauf
  läuft auf dem OVMS als ein einziges Skript, stoppt nur seinen eigenen CAN-Logger, gibt
  die Datei aus, löscht sie und prüft, dass kein Logger mehr in sie schreibt. "Fehler
  auslesen" nutzt ihn nie.

## Roadmap

Bisher: bekannte Steuergeräte lesen, dekodieren, anzeigen, Fehlerspeicher löschen (hinter
dem Schalter), RDKS mit Sensor-IDs, Zeitangaben je Fehler auf Knopfdruck, Reifendruck-Karte
mit RDKS-Zustand, Zellwerte des Hochvoltakkus, Dashboard mit Ladestand, SOH und
Gesamtkilometer. Danach geplant: Scan und Erkennung
unbekannter Steuergeräte, natives Rust-SSH und Packaging für die Weitergabe, später ein
OVMS-Geräte-Plugin mit derselben Dekodier-Logik.
