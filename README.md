# Sternwarte-451

Offene Telemetrie- und Diagnosewerkzeuge für den **smart fortwo 451 electric drive
(3. Generation, ED3)**. Wie in einer Sternwarte wird hier beobachtet und gedeutet, was das
Auto auf seinen Bussen erzählt.

> Status: **Work in Progress**. Was am echten Fahrzeug bestätigt ist, steht ausdrücklich dabei;
> alles andere ist Arbeitsstand. Erprobt ist alles an einem einzigen Auto.

[Impressum](#impressum)

## Die drei Teile

1. **Fehlerspeicher-App "Sternwarte 451ED"** (`app/`): Desktop-App (Tauri, erprobt unter Linux), die
   über das OVMS die Fehlerspeicher von vierzehn Steuergeräten ausliest, im Klartext erklärt und auf
   Wunsch löscht (den Airbag nur lesend). Auf Knopfdruck zeigt sie außerdem den Reifendruck und die
   Zellwerte des Hochvoltakkus: Spannung und Kapazität jeder der 93 Zellen als Balkendiagramm,
   auffällige und schwächste Zellen, Temperaturfühler, Ladestand und Gesundheit (SOH). Ein
   Dashboard zeigt Ladestand, Gesundheit (SOH) und Gesamtkilometer; die Werte liest schon der
   Verbindungstest beim Start, nur aus Metriken des OVMS. Details in
   [`app/README.md`](app/README.md).
2. **OVMS-Plugins** (`ovms-plugin/`), laufen auf dem OVMS-Modul im Auto:
   - `tpms451.js` bringt Reifendruck und Zustand der Reifendruckkontrolle (RDKS) in die
     Standard-Anzeigen von OVMS-App und Quarz.
   - `ladelog451.js` zeichnet jeden Ladevorgang minutengenau auf der SD-Karte des OVMS auf
     ([ADR 0016](docs/adr/0016-ladeprotokoll-ueber-ovms-plugin.md)). Es liest nur Metriken und
     sendet nichts ans Auto. Aufgezeichnet wird die Batterieseite: Ladestand, echter Ladestand,
     Spannung, Strom, Leistung, kWh. Zellwerte, Temperaturen und Ladegerätwerte stehen nur
     drin, wenn sie frisch sind; seit Plugin 1.1 bleiben veraltete Werte leer. Die Dateien
     liegen unter `/sd/usr/sternwarte/ladung/` (eine CSV je Ladevorgang, SD-Karte nötig).
     Installation: Datei nach `/store/scripts/lib/ladelog451.js` kopieren, in
     `/store/scripts/ovmsmain.js` die Zeile `ladelog451 = require('lib/ladelog451');`
     ergänzen, dann `script reload`. Der Knopf "Ladevorgänge" der App holt die Dateien in
     einer SSH-Sitzung und räumt danach die SD-Karte auf: gelöscht wird nur, wenn eine lokale
     Kopie mit gleichem Namen da ist, sich ohne Probleme lesen lässt und mit einem Zeilenende
     endet, ihre Größe zur Anzeige des OVMS passt (bei k und M nur auf die gerundete Anzeige
     genau, der Inhalt wird nicht Byte für Byte verglichen) und die Datei abgeschlossen ist oder
     eine jüngere gelistet wird; die jüngste unfertige Datei bleibt. Ist die Kopie größer als
     angezeigt, bleibt die Datei auf dem OVMS und die Karte meldet es (eine größer angezeigte
     Datei wird neu geholt). Nicht verfügbar sind die
     Netzseite und der Wirkungsgrad, die liefert dieses Auto nicht. Beim Laden ohne Zündung
     gab das BMS im ersten Test (05.12.2026) keine Zellwerte.
3. **Datengrundlagen** (`dbc/`, `doc/`, `tools/`): DBC-Dateien der Broadcast-Signale,
   UDS/KWP-Referenz der Steuergeräte, Auswerteskripte für CAN-Mitschnitte.

## Was du brauchst

"Erprobt" heißt hier: so am eigenen Auto im Einsatz. Alles andere ist nicht ausprobiert, auch
wenn es nach Doku und Quelltext gehen sollte.

**Am Auto**

| Teil | Stand | Hinweise |
|---|---|---|
| smart fortwo 451 electric drive, 3. Generation (ED3) | erprobt (ein Cabrio) | Ältere ED (1. und 2. Generation) und Verbrenner-451 sind ungeprüft; Steuergeräte und Akku unterscheiden sich. |
| OVMS v3 (Open Vehicle Monitoring System) | erprobt: v3.3 mit Firmware 3.3.006 | Fahrzeugtyp "Smart ED Gen.3" (`SE`) in der OVMS-Konfiguration. Das Mobilfunkmodem braucht die Sternwarte nicht, nur OVMS-App und Quarz unterwegs. |
| Kabel OBD-II auf DB9 für OVMS | erprobt | Laut OVMS-Doku zum smart ED: Teilenummer 1441200 (rechts) oder 1139300 (links). |
| SD-Karte im OVMS | erprobt | Nur für das Ladeprotokoll (`ladelog451.js`). |
| Antennen (GSM, GPS) | nicht nötig | Nur für die Handy-Apps unterwegs. |

Am OVMS muss `xse canwrite` eingeschaltet sein, sonst antworten die Steuergeräte nicht (Grund und
Folgen in [`app/README.md`](app/README.md#voraussetzungen)).

**Netz:** OVMS und Rechner im selben lokalen Netz (WLAN). Die App spricht per SSH direkt mit dem
Modul; OVMS-Server, Mobilfunk und Handy-App braucht sie nicht. Das OVMS ist per mDNS-Name
(etwa `ovms.local`) oder Adresse erreichbar.

**Rechner**

| System | Stand | Hinweise |
|---|---|---|
| Linux | erprobt | `webkit2gtk-4.1`, `ssh`, `sshpass`; für `.local`-Namen nss-mdns |
| macOS | nur die erste Fassung erprobt | Die erste Fassung lief am 13.08.2026 auf einem Mac mit Apple Silicon am Auto. `ssh` ist eingebaut, `sshpass` wurde aus dem Quelltext gebaut, `.local`-Namen löst macOS selbst auf. Der heutige Stand ist dort ungeprüft. Gebaut werden muss auf einem Mac. |
| Windows | derzeit nicht | Die Oberfläche liefe (WebView2), aber für `sshpass` gibt es unter Windows keinen Ersatz. Ungeprüfter Umweg: WSL. Ein eigener SSH-Client in der App würde das lösen ([ADR 0002](docs/adr/0002-ssh-transport-mit-sshpass.md)). |

Fertige Programmdateien gibt es nicht; gebaut wird aus dem Quelltext mit Node und Rust
([`app/README.md`](app/README.md#bauen)).

**Wann das Auto antwortet:** Zum Auslesen der Fehlerspeicher muss die Zündung an sein. Zellwerte
des Hochvoltakkus (Spannung je Zelle, Fühler, Kapazität) nur mit eingeschalteter Zündung
beurteilen: Beim Laden ohne Zündung kamen sie am 05.12.2026 nicht frisch ins OVMS, die Anzeige
zeigte einen älteren Stand. Ladestand, Spannung, Strom und Leistung des Akkus sind beim Laden
frisch.

## Wie alles zusammenhängt: Auto, OVMS, Quarz, Sternwarte

```
 smart 451 ED ── CAN (OBD-Stecker) ──> OVMS-Modul im Auto
                                         │  Fahrzeugmodul "smart ED 3. Gen" (SOC, Laden, Klima …)
                                         │  Plugin tpms451.js (Reifendruck, RDKS-Zustand)
                                         │
             ┌───────────────────────────┴────────────────────────────┐
             │ Mobilfunk/WLAN über den OVMS-Server                    │ lokales Netz (SSH)
             ▼                                                        ▼
   OVMS-App (offiziell) und Quarz (iOS)                  Sternwarte 451ED (diese App)
   Anzeige, Benachrichtigungen, Fernbedienung            Fehlerspeicher lesen/löschen,
                                                         RDKS-Diagnose, Zeitangaben,
                                                         Zellwerte des HV-Akkus
```

- **OVMS** (Open Vehicle Monitoring System) ist das Modul am OBD-Stecker. Es liest den CAN-Bus
  mit, stellt Messwerte als "Metriken" bereit und schickt sie über den OVMS-Server an die
  Handy-Apps. Für Diagnoseanfragen an Steuergeräte hat es den Befehl
  `obdii can1 request device`.
- **Quarz** ist ein kostenloser iOS-Client für OVMS (Drittanbieter). Er zeigt dieselben Metriken
  wie die offizielle OVMS-App und hat eine OVMS-Konsole eingebaut.
- **Das Plugin `tpms451.js`** schließt eine Lücke: Das smart-ED-Fahrzeugmodul der OVMS-Firmware
  kennt keinen Reifendruck. Das Plugin liest die RDKS-Botschaft 0x2FF mit und schreibt die
  Standard-Metriken `v.t.pressure` und `v.t.alert`. Deshalb zeigen **OVMS-App und Quarz** die
  Reifendrücke, und `tpms status` in der OVMS-Konsole ebenfalls. Fordert das RDKS die Warnlampe
  an, schickt das Plugin eine Benachrichtigung an beide Apps.
- **Die Sternwarte-App** spricht dagegen direkt per SSH mit dem OVMS im lokalen Netz und nutzt es
  als Diagnose-Schnittstelle: Fehlerspeicher lesen und löschen, Sensor-IDs und Zeitangaben
  abfragen, die Zellwerte des Hochvoltakkus anzeigen (nur Metriken, die das OVMS ohnehin vom
  Batteriesteuergerät vorhält). Sie braucht keinen OVMS-Server und keine Handy-App.

Wichtig beim Lesen der Reifendrücke: Was OVMS-App, Quarz und `tpms status` zeigen, ist die
Deutung durch das Plugin. Die Sensoren senden erst beim Fahren regelmäßig; im Stand zeigt das
Plugin je Rad den **letzten echten Wert**. Eine Warnstufe gibt es nur, wenn das RDKS selbst die
Warnlampe anfordert. Die Sternwarte-App liest den letzten 0x2FF-Frame selbst und schreibt an jedes
Rad, ob der Druck aktuell ist oder der letzte bekannte Wert aus `v.t.pressure`
(siehe [`doc/rdks_451.md`](doc/rdks_451.md)). Beides ersetzt nicht die Reifendruckkontrolle
des Fahrzeugs; maßgeblich ist die Warnlampe im Kombiinstrument.

## Reifendruckkontrolle (RDKS): was bekannt ist

Ausführlich in [`doc/rdks_451.md`](doc/rdks_451.md). Kurz:

- **Broadcast 0x2FF** ist die Daimler-Botschaft TPM_A1, einmal pro Sekunde bei eingeschalteter
  Zündung: Byte 0 Zustand (normal, Störung, Hochlauf), Byte 1 Lampenanforderungen
  (Bit 5 Störung, Bit 3 Druckverlust), **Bytes 3 bis 6 die Drücke vorne links, vorne rechts,
  hinten links, hinten rechts** in 2,5-kPa-Schritten, 0xFF = kein Signal. Die Radzuordnung ist
  am 26.09.2026 durch Aufpumpen einzelner Räder bestätigt.
- **Diagnose** des RDKS-Steuergeräts (N88, Hersteller Schrader) über **0x6B8 → 0x4F8, KWP2000**,
  nur bei eingeschalteter Zündung: Fehlerspeicher lesen (`18 02 FF 00`) und löschen
  (`10 92`, `14 FF 00`), eingelernte Sensor-IDs (`21 01`), Umgebungsdaten je Fehler (`17 xx xx`).
  Am echten Auto bestätigt.

## Weitere Steuergeräte

Am OBD-Stecker antworten vierzehn Steuergeräte: Hochvolt-Batterie, Antriebssteuerung, Inverter,
Ladegerät, Telematik, Crash-Hochvoltabschaltung, Kombiinstrument, Wählhebel, Klima, RDKS, SAM
(auch Verdeck), ESP/ABS, Lenkung und sehr wahrscheinlich der Airbag (SAM, ESP, Lenkung, RDKS und
Airbag nur bei eingeschalteter Zündung). Die App liest alle vierzehn, den Airbag nur lesend.
Adressen, Protokolle und Dienste stehen zentral in
[`doc/steuergeraete_451.md`](doc/steuergeraete_451.md).

Zwei Lehren aus dem Live-Betrieb:
- `19 02 FF` liefert bei Batterie, Antrieb und Ladegerät auch Einträge mit Status 0x40/0x50
  ("Test in diesem Zyklus nicht abgeschlossen"). **Das sind keine Fehler.** Echte Fehler tragen
  das Bit "bestätigt" (0x08); die App fragt deshalb `19 02 08`.
- Zeitangaben zu einem Fehler speichern die Steuergeräte nicht als Datum, sondern als
  **Kilometerstand beim ersten und letzten Auftreten** (16-km-Raster), Häufigkeit und Zahl der
  Fahrzyklen seitdem (UDS `19 06`, KWP `17`).

## Was hier liegt

| Pfad | Inhalt |
|---|---|
| `app/` | Fehlerspeicher-App (Rust-Kern, Tauri, SvelteKit), siehe `app/README.md` |
| `ovms-plugin/tpms451.js` | OVMS-Plugin für Reifendruck und RDKS-Zustand |
| `ovms-plugin/ladelog451.js` | OVMS-Plugin Ladeprotokoll auf der SD-Karte, mit Tests (`node --test ovms-plugin/`) |
| `dbc/smart451.dbc` | DBC mit **bestätigten** Broadcast-Signalen (SOC, HV, Geschwindigkeit, Gang, Verbrauch, Reifendruck 0x2FF u.a.) |
| `dbc/smart451_candidates.dbc` | **Unbestätigte** Kandidaten aus dem Mercedes B250e und dem Benziner-451 |
| `dbc/gen_dbc.py`, `gen_candidates.py` | Generatoren für die DBCs |
| `doc/steuergeraete_451.md` | **Zentrale Übersicht aller Steuergeräte**: Adressen, Protokolle, Bedingungen, bestätigte Dienste, Fallstricke |
| `doc/rdks_451.md` | RDKS: Botschaft 0x2FF (TPM_A1), Diagnose des N88, Fehlercodes, Radzuordnung |
| `doc/uds_451.md` | UDS-Referenz: Steuergeräte-Adressen und PIDs, Protokollmechanik, Leitfaden Fehlerspeicher |
| `doc/re_v0.2.md`, `doc/validation.md`, `doc/candidates_notes.md` | Reverse-Engineering-Notizen und Validierung |
| `docs/adr/` | **Architekturentscheidungen** (ADR): was entschieden wurde, warum und mit welchen Kosten; vor Umbauten an Transport, Löschschutz, Klartexten oder Datenschutz lesen |
| `tools/` | Offline-Auswertungsskripte für CRTD-Mitschnitte |

## OVMS schonen

Das OVMS-Modul (ESP32) ist robust im Alltag, verträgt aber keine Dauerlast auf der Konsole.
Belegt am 26.09.2026 mit Firmware 3.3.006:
- Eine neue SSH-Anmeldung alle paar Sekunden ließ das Modul abstürzen. Mehrere Befehle deshalb
  in **einer** Sitzung bündeln. Die App tut das je Knopfdruck, auch beim Auslesen aller
  Steuergeräte und beim Löschen (auch "Alle Fehler löschen": eine Sitzung für alle Module).
- Schnelles Starten und Stoppen von CAN-Mitschnitten auf die SD-Karte (`can log start vfs`)
  löste einmal einen Absturz im Log-Modul aus. Ein Skript, das über SSH per `script eval`
  die Ausgabe von `OvmsCommand.Exec` weiterreicht, ließ einmal den Watchdog des Skript-Tasks
  zuschlagen (Neustart). Die App nutzt diesen Mitschnitt-Weg deshalb derzeit gar nicht: Die
  Zeitangaben der KWP-Module sind bis zu einem sicheren Umbau abgeschaltet, die der
  UDS-Module laufen weiter über den normalen Diagnoseweg.
- Die beobachteten Abstürze hatten am Auto keine erkennbaren Folgen; das OVMS startete jeweils
  in Sekunden neu. Eine Garantie ist das nicht.

## Herkunft und Dank

Die Signal- und PID-Definitionen sind aus offenen Projekten zusammengetragen:
- **OVMS** (openvehicles, Open Vehicle Monitoring System), Modul `vehicle_smarted` (MIT)
- **ED_BMSdiag** (MIT) und **ED4scan** von MyLab-odyssey (die Referenz für die 451-ED-Diagnose)
- **OVMS**-Modul `vehicle_mercedesb250e` für den Quervergleich
- Hackaday-Projekt #19931 und dvelazquez/CarDataLogger für den Benziner-451
- Daimler-Botschaftskataloge W203/W204 aus rnd-ash/MBUX-Port für die Deutung von TPM_A1

Dieses Repo steht unter **GPL-3.0-or-later** (vollständiger Lizenztext in `LICENSE`). Die
übernommenen Signal- und Diagnosedefinitionen stammen aus OVMS und ED_BMSdiag, beide unter der
**MIT-Lizenz**; deren Urheber- und Lizenzhinweise stehen in `NOTICE`. Sternwarte-451 ist ein
privates, nicht kommerzielles Freizeitprojekt ohne Einnahmen und ohne Datenerhebung.

## Haftung und Sicherheit

Bitte vor der ersten Benutzung lesen.

**Was die Werkzeuge tun.** Die App Sternwarte 451ED liest über ein OVMS-Modul die
Fehlerspeicher von Steuergeräten des smart fortwo 451 electric drive aus. Löschen ist
möglich, aber ab Werk gesperrt: Der Schalter „CAN-Write“ springt bei jedem Start auf
„Nur-Lesen“ zurück, und vor jedem Löschvorgang kommt eine Rückfrage. Gelöscht wird nur,
wenn das OVMS in derselben Sitzung Stillstand meldet, und erst nachdem ein Befund als Datei
gespeichert ist. Die App flasht nicht, codiert nicht, steuert keine Aktoren an und nutzt
keinen Security-Access. Auch Leseanfragen sind Botschaften, die das OVMS auf den CAN-Bus
sendet. Beim smart-ED-Modul der OVMS-Firmware ist das Senden erst mit der Einstellung
`xse canwrite` möglich (`config set xse canwrite yes`, siehe `vehicle_smarted.cpp`); ohne
sie bekommt die App keine Antworten. Diese Einstellung gibt zugleich die eigenen
Schreibbefehle des OVMS frei.

**Experimentell, ohne Gewähr.** Alle Deutungen beruhen auf Reverse Engineering und offenen
Quellen, nicht auf Herstellerunterlagen. Erprobt ist die App nur an einzelnen Fahrzeugen und
mit der OVMS-Firmware 3.3.006 (erprobte Steuergeräte: [`doc/steuergeraete_451.md`](doc/steuergeraete_451.md)).
Klartexte, Zeitangaben, Reifendrücke und Akkuwerte können falsch sein. Auch Leseanfragen belasten
CAN-Bus und OVMS; ein Neustart des OVMS ist beobachtet worden. Folgen für das Auto wurden
dabei nicht beobachtet, garantiert ist das nicht.

**Nur am stehenden Fahrzeug.** Nur benutzen, wenn das Fahrzeug sicher abgestellt ist:
Zündung an, nicht fahrbereit, Feststellbremse angezogen. Nie während der Fahrt, auch nicht
vom Beifahrersitz aus. Längeres „Zündung an“ entlädt die 12-V-Batterie.

**Fehlerspeicher löschen.** Löschen behebt keinen Fehler. Besteht die Ursache fort, kommt
der Eintrag wieder. Mit dem Eintrag verschwinden Kilometerstand, Zeitangaben und Häufigkeit,
die eine Werkstatt zur Diagnose braucht. Einträge zu Hochvolt-Batterie, Isolation,
Crash-Hochvoltabschaltung, ESP/ABS oder Lenkung vor dem Löschen in einer Fachwerkstatt
klären lassen. Die Steuergeräte Hochvolt-Batterie (BMS), Crash-Hochvoltabschaltung (CSHV),
ESP/ABS und Lenkung (EPS) löscht die App nur einzeln und erst nach einer zweiten, eigenen
Rückfrage; „Alle Fehler löschen“ überspringt sie. Einträge zu Isolation in anderen
Steuergeräten, etwa im Ladegerät, löscht sie ohne diese Sperre. Den Fehlerspeicher des
Airbag-Steuergeräts liest die App nur, löschen kann sie ihn nicht. Nur am eigenen Fahrzeug
löschen oder mit Zustimmung des Eigentümers, bei Leasing- und Finanzierungsfahrzeugen also
nicht ohne Rücksprache. Die App ist nicht dafür gedacht, Fehler vor einem Verkauf oder einer
Hauptuntersuchung zu verbergen.

**Reifendruck.** Die Reifendrücke in der App und im OVMS-Plugin `tpms451.js` sind eine
Deutung mitgelesener Botschaften; das Plugin zeigt im Stand den letzten empfangenen Wert. Sie
ersetzen nicht die Reifendruckkontrolle des Fahrzeugs. Maßgeblich bleibt die Warnlampe im
Kombiinstrument.

**Hochvolt.** Das Fahrzeug hat ein Hochvoltsystem mit lebensgefährlicher Spannung. Diese
Software ist keine Anleitung für Arbeiten am Fahrzeug. Hochvolt-Bauteile nie selbst öffnen;
Fehler am Hochvoltsystem gehören in eine Fachwerkstatt mit Hochvolt-Qualifikation. Ladestand,
Gesundheit (SOH), Zellspannungen und Kapazitäten in der App meldet das Batteriesteuergerät über
das OVMS; SOH und Kapazitäten sind Schätzungen des Batteriesteuergeräts. Sie ersetzen keine
Prüfung des Akkus in einer Fachwerkstatt mit Hochvolt-Qualifikation.

**Veränderte Fassungen.** Forks und von Dritten weitergegebene, veränderte Fassungen sind vom
Autor nicht geprüft. Nach der GPL müssen sie als verändert gekennzeichnet sein.

**Haftung.** Sternwarte-451 ist ein privates, nicht kommerzielles Freizeitprojekt und wird
unentgeltlich überlassen: keine Einnahmen, keine Werbung, keine Datenerhebung. Die Software
ist experimentell und nur an einzelnen Fahrzeugen erprobt; zugesicherte Eigenschaften gibt es
nicht. Der Autor haftet nach deutschem Recht nur für Vorsatz und grobe Fahrlässigkeit sowie
für arglistig verschwiegene Mängel (§§ 521, 523, 524 BGB). Für Schäden aus der Verletzung von
Leben, Körper oder Gesundheit und nach zwingenden gesetzlichen Vorschriften gilt die
gesetzliche Haftung. Ergänzend gelten die Ziffern 15 bis 17 der GNU General Public License.

**Marken.** Sternwarte-451 ist ein unabhängiges Projekt. Es ist weder mit den Inhabern der
Marken smart, Mercedes-Benz oder XENTRY noch mit dem OVMS-Projekt verbunden und wird von ihnen
weder beauftragt noch geprüft noch unterstützt. Die Namen dienen nur der Angabe, für welches
Fahrzeug und welche Hardware die Software bestimmt ist. Alle Marken gehören ihren jeweiligen
Inhabern. Herstellerdaten (etwa XENTRY/DAS-Datenbanken) sind nicht enthalten und werden nicht
verwendet.

**Lizenz.** GPL-3.0-or-later, siehe [`LICENSE`](LICENSE). Herkunft der Daten und
Fremdlizenzen: [`NOTICE`](NOTICE).

**Kontakt.** Fehler bitte als GitHub-Issue melden.

## Liability and safety

Please read before first use.

**What the tools do.** The Sternwarte 451ED app reads the fault memories of control units in
the smart fortwo 451 electric drive through an OVMS module. Clearing faults is possible but
locked by default: the "CAN-Write" switch returns to "read-only" on every start, and every
clearing asks for confirmation. Faults are cleared only if the OVMS reports a stationary
vehicle in the same session, and only after a report has been saved as a file. The app does
not flash, code or actuate anything and does not use security access. Even read requests are
messages the OVMS sends on the CAN bus. With the smart ED vehicle module of the OVMS
firmware, sending requires the setting `xse canwrite` (`config set xse canwrite yes`, see
`vehicle_smarted.cpp`); without it the app gets no answers. This setting also enables the
OVMS's own write commands.

**Experimental, no warranty.** All interpretations are based on reverse engineering and
public sources, not on manufacturer documentation. The app has only been tested on a few
vehicles and with OVMS firmware 3.3.006 (tested control units:
[`doc/steuergeraete_451.md`](doc/steuergeraete_451.md)). Descriptions, timestamps, tyre
pressures and battery values may be wrong. Even read requests put load on the CAN bus and the
OVMS; an OVMS reboot has been observed. No effect on the car was observed, but this is not
guaranteed.

**Stationary vehicle only.** Use only when the vehicle is safely parked: ignition on, not
ready to drive, parking brake applied. Never while driving, not even from the passenger seat.
Keeping the ignition on for a long time drains the 12 V battery.

**Clearing fault memory.** Clearing does not fix anything. If the cause persists, the entry
comes back. Clearing also deletes the mileage, timestamps and frequency data a workshop needs
for diagnosis. Have entries related to the high-voltage battery, insulation, crash
high-voltage shutoff, ESP/ABS or steering checked by a qualified workshop before clearing
them. The app clears the control units for the high-voltage battery (BMS), crash
high-voltage shutoff (CSHV), ESP/ABS and steering (EPS) only one at a time and only after a
second, separate confirmation; "Alle Fehler löschen" (clear all) skips them. It clears
insulation faults in other control units, such as the charger, without this lock. The fault memory of the
airbag control unit is read only; the app cannot clear it. Clear faults only on your own
vehicle or with the owner's consent, so not on leased or financed vehicles without asking.
The app is not meant to hide faults before a sale or a roadworthiness inspection.

**Tyre pressure.** Tyre pressures shown in the app and by the OVMS plugin `tpms451.js` are an
interpretation of monitored messages; while parked, the plugin shows the last value received.
They do not replace the vehicle's tyre pressure monitoring system. The warning lamp in the
instrument cluster is what counts.

**High voltage.** The vehicle has a high-voltage system with potentially lethal voltage. This
software is not a guide for working on the vehicle. Never open high-voltage components
yourself; faults in the high-voltage system belong in a workshop qualified for high-voltage
work. State of charge, state of health (SOH), cell voltages and capacities shown in the app are
reported by the battery management system through the OVMS; SOH and capacities are estimates of
the battery management system. They do not replace an inspection of the battery by a workshop
qualified for high-voltage work.

**Modified versions.** Forks and modified versions passed on by others have not been reviewed
by the author. Under the GPL they must be marked as modified.

**Liability.** Sternwarte-451 is a private, non-commercial hobby project and is provided free
of charge: no income, no advertising, no data collection. It is experimental and has only been
tested on a few vehicles; no properties are guaranteed. Sections 15 to 17 of the GNU General
Public License apply. Where German law applies, the author is liable only for intent and gross
negligence and for fraudulently concealed defects (sections 521, 523, 524 German Civil Code);
liability for injury to life, body or health and under mandatory statutory provisions remains
unaffected.

**Trademarks.** Sternwarte-451 is an independent project. It is not affiliated with,
commissioned, reviewed or endorsed by the owners of the trademarks smart, Mercedes-Benz or
XENTRY, nor by the OVMS project. These names are used only to state which vehicle and hardware
the software is intended for. All trademarks belong to their respective owners. No
manufacturer data (such as XENTRY/DAS databases) is included or used.

**License.** GPL-3.0-or-later, see [`LICENSE`](LICENSE). Data sources and third-party
licenses: [`NOTICE`](NOTICE).

**Contact.** Please report bugs as GitHub issues.

## NIEMALS committen

CAN-Mitschnitte und Logs enthalten die **Fahrzeug-Identnummer (VIN)**, und die
OVMS-Konfiguration enthält **Server-Zugangsdaten**. Beides gehört nicht ins Repo.
Die `.gitignore` sperrt Dumps, Logs und zugangsdatenhaltige Skripte.

## Impressum

Angaben nach § 18 Abs. 1 Medienstaatsvertrag

Marek Czernohous\
Im Schlauch 8\
79280 Au

Kontakt: Fehlermeldungen und Fragen bitte als GitHub-Issue.

Dies ist ein privates, nicht kommerzielles Projekt.
