# ADR 0001: Das OVMS im Auto ist die Diagnoseschnittstelle der App

- **Status:** Angenommen
- **Datum:** 13.08.2026 (Spezifikation und erster Live-Test); Löschen über denselben Weg seit 20.08.2026, am Auto bestätigt am 26.09.2026
- **Entschieden von:** Marek
- **Belege:** 1260b23 und b07633f (`docs/superpowers/specs/2026-08-13-fehlerspeicher-tool-design.md`), 6ffbc7e, 87a6b82, 70816f8, 6224e79, 98ac6bb, be31f48, 0d18459, f1ae64f, f81abf5, f4db5c2, `app/core/src/ovms.rs` (`request()`, `session()`, `parse_ovms_output()`, `CELL_COMMANDS`), `app/src-tauri/src/commands.rs` (Trait `Bus`), `doc/steuergeraete_451.md`, `README.md` (Abschnitt „Wie alles zusammenhängt“), `BACKLOG.md`, Arbeitsnotizen vom 04.08., 08.08., 09.08. und 26.09.2026 (lokal)

## Kontext

Anlass war ein sporadischer Fehler der Reifendruckkontrolle (RDKS). Die Spezifikation vom
13.08.2026 setzt das Ziel: ein offenes Werkzeug, mit dem Fahrerinnen und Fahrer eines smart
451 electric drive mit OVMS den Fehlerspeicher auslesen, dekodieren und verstehen, ohne einen
Werkstatt-Tester zu kaufen. Die Spezifikation vermerkt Mareks Freigabe mit „passt“.

Der 451 ist Mercedes-Plattform, die Werkstatt diagnostiziert ihn mit DAS. Die Gerätesuche vom
04.08.2026 (Arbeitsnotiz) fand vor allem Handtester und Werkstattsysteme (siehe Alternativen).
Das OVMS (v3.3, Firmware 3.3.006) steckte seit Anfang August am OBD-Stecker. Gekauft war es
für CAN-Mitschnitte auf SD-Karte und die Überwachung der 12-V-Batterie; als Fehlerlöscher galt
es laut smart-Forum am 451 als untauglich. Das smart-ED-Fahrzeugmodul der Firmware kennt selbst
keinen Fehlerspeicher (Arbeitsnotiz 08.08.2026). Für eigene Diagnoseanfragen hat die Firmware
den Befehl `obdii can1 request device <tx> <rx> <hex>` (ISO-TP, 11-Bit-Kennungen). Der
OVMS-Server überträgt nur Metriken (Arbeitsnotiz 09.08.2026); alles darüber hinaus geht nur
direkt am Modul.

## Entscheidung

Die App nutzt das OVMS im Auto als einzige Diagnoseschnittstelle und bringt keine eigene
CAN-Hardware mit. Sie spricht das Modul im lokalen Netz über dessen SSH-Konsole an
([ADR 0002](0002-ssh-transport-mit-sshpass.md)) und schickt jede Diagnoseanfrage als
`obdii can1 request device <tx> <rx> <Anfrage>`: bei UDS `19 02 08`, `19 06` und `14 FF FF FF`,
bei KWP2000 `10 81`, `18 02 FF 00`, `10 92`, `14 FF 00` und beim RDKS `21 01`. Dazu liest sie,
was das OVMS ohnehin vorhält: Metriken (`metrics list v.p.speed`, `v.t.pressure`, `v.t.alert`,
`v.e.on`, für die Zellwerte `v.b.`, `v.c.charging` und `m.monotonic`, f4db5c2,
[ADR 0011](0011-zellwerte-aus-ovms-metriken.md)) und den letzten Frame der Botschaft 0x2FF aus
dem RE-Werkzeug (`re list can1/2ff`), das das Plugin `tpms451.js` startet. Den Weg über OVMS-Server und Mobilfunk nutzt sie nicht
(Nicht-Ziel der Spezifikation: „nur lokales Netz“).

Umgesetzt in `app/core/src/ovms.rs` (`request()`, `session()`; `parse_ovms_output()` wertet nur
eine Ausgabe mit der Kopfzeile `<tx>[<rx>] <req>: Response:` als Antwort, be31f48). Der Trait
`Bus` in `app/src-tauri/src/commands.rs` trennt den Ablauf vom Transport (98ac6bb).

Voraussetzung am Modul ist die Einstellung `xse canwrite` (`config set xse canwrite yes`). Das
smart-ED-Fahrzeugmodul startet den CAN-Bus nur hörend und sendet erst mit ihr; auch eine
Leseanfrage ist eine Botschaft auf dem Bus (0d18459, belegt am Quelltext `vehicle_smarted.cpp`).
Der Schalter „CAN-Write“ der App ist davon unabhängig und gibt nur das Löschen in der App frei
(70816f8).

## Konsequenzen

**Gewinn:**

- Außer dem Modul, das ohnehin im Auto steckt, braucht es keine Hardware.
- Reichweite, Stand 26.09.2026: Vierzehn Steuergeräte antworten am OBD-Stecker, die App liest
  alle vierzehn (`doc/steuergeraete_451.md`). Die Annahme vom August, RDKS, SAM und ESP seien
  über das OVMS nicht erreichbar, beruhte auf Suchläufen ohne Zündung.
- Löschen geht über denselben Weg: Am 26.09.2026 bestätigte das RDKS `10 92` mit `50 92` und
  `14 FF 00` mit `54 FF 00`, danach war die Fehlerliste leer (6224e79, 98ac6bb). Die Forenaussage
  vom August trifft auf dieses Fahrzeug damit nicht zu.

**Kosten und Risiken:**

- Die App hängt am Verhalten der Firmware 3.3.006. Deren Poller ordnet die Antworten auf
  `3E 01` und `17 xx xx` nicht zu (`doc/steuergeraete_451.md`); KWP-Zeitangaben gehen deshalb
  nur über einen eigenen Mitschnitt ([ADR 0004](0004-kein-script-eval-mit-ausgabe.md)).
  Konsolenzeilen über 800 Zeichen schneidet die Konsole stumm ab (f81abf5).
- Das Modul ist empfindlich: Am 26.09.2026 startete es laut Arbeitsnotiz dreimal neu (11:30
  SSH-Dauerabfrage, 14:42 Starten und Stoppen des CAN-Loggers, 14:58 `script eval` mit
  Exec-Ausgabe; [ADR 0003](0003-eine-ssh-sitzung-je-vorgang.md),
  [ADR 0004](0004-kein-script-eval-mit-ausgabe.md)).
- `xse canwrite` gibt zugleich die eigenen Schreibbefehle des OVMS frei. Auf Mareks Modul ist
  die Einstellung gesetzt (f1ae64f); ob die App sie wirklich braucht, ist am Modul noch nicht
  geprüft (`BACKLOG.md`, Stand 23.10.2026).
- SAM, ESP/ABS, Lenkung, RDKS und Airbag antworten nur bei eingeschalteter Zündung, die übrigen
  Module bei wachem Bus. Wer die App nutzt, braucht ein OVMS, dessen Modul-Passwort und Zugang
  zum selben lokalen Netz.

## Erwogene Alternativen

Belegt in der Gerätesuche vom 04.08.2026 (Arbeitsnotiz) und in der Spezifikation:

- **Werkstatt-Tester kaufen (Foxwell, Xentry):** genau das wollte die Spezifikation vermeiden.
  Foxwell NT530/NT710 war laut Forenbericht das einzige Handgerät mit belegtem Erfolg am 451 ED.
- **MB-Star-C4-Klon mit DAS auf einem alten Windows-Notebook (200 bis 400 Euro):** laut
  Forenbericht ein funktionierender Weg bis in die Hochvolt-Ebene; Forenrat: Software nicht
  neuer als 2012, Klone fallen oft nach zwei bis drei Jahren aus. Proprietär, passt also nicht
  zum Ziel eines offenen Werkzeugs.
- **iCarsoft MB V2.0 (139 Euro):** Handgerät, führt den 451 und das RDKS; die Hochvolt-Steuergeräte
  des ED sind unbestätigt.
- **Generischer ELM327:** erreicht nur die abgasrelevanten Steuergeräte, die Karosseriemodule
  samt RDKS bleiben außen vor.

## Neu prüfen, wenn

- die App Fahrerinnen und Fahrer ohne OVMS erreichen soll.
- eine neuere OVMS-Firmware die Antworten auf `17 xx xx` im Poller zuordnet oder die Konsole
  anders behandelt.
- die Prüfung von `xse canwrite` am Modul (`BACKLOG.md`) zeigt, dass die App ohne die
  Einstellung lesen kann.
