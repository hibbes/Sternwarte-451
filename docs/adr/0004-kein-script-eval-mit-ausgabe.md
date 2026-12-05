# ADR 0004: `script eval` über SSH nur ohne Befehlsausgabe, der KWP-Mitschnitt bleibt abgeschaltet

- **Status:** Angenommen
- **Datum:** 26.09.2026 (nachmittags Mitschnitt nur noch experimentell, abends ganz abgeschaltet als Punkt S7 der Sicherheitsrunde)
- **Entschieden von:** Marek
- **Belege:** cc9a309, 72c99ff, aeb9b45, 609f7bc, 0972091, b4397fe, e3410f6, 65ff0ce, ca350fb, f81abf5, `app/src-tauri/src/commands.rs` (`KWP_CAPTURE_ENABLED`, `times_report()`, `kwp_capture_times()`), `app/core/src/capture.rs` (`kwp_times_script()`, `JS_SETUP`, `JS_RUN`, Tests mit nachgebildeter OVMS-Konsole), `ovms-plugin/tpms451.js` (Kopfkommentar, `exports.dump`), `docs/superpowers/plans/2026-09-26-rdks-erweiterung.md` (Nachtrag 26.09. nachmittags, Sicherheitsrunde S7), `app/README.md`, `BACKLOG.md`, Arbeitsnotizen vom 08.08. und 26.09.2026 (lokal)

## Kontext

KWP-Steuergeräte liefern die Zeitangaben eines Fehlers (Kilometer beim ersten und letzten
Auftreten, Häufigkeit, Fahrzyklen) über den Dienst `17 <hi> <lo>`. Die Antwort `57 01 <hi> <lo>`
verwirft der OVMS-Poller, weil er 0x17 als Dienst mit 8-Bit-PID behandelt und `57 <hi>` erwartet
(`vehicle_poller.h`, Kopfkommentar von `capture.rs`). Deshalb ein Rohweg: Das OVMS sendet die
Anfrage `03 17 hi lo` und die ISO-TP-Flusskontrolle `30 00 00` als rohe Frames, schneidet beide
Adressen des Moduls in eine Temp-Datei auf seiner SD-Karte mit (`/sd/n88.crtd`), und die App
setzt die Antwort daraus zusammen. Das geht nur aus JavaScript auf dem Modul (Duktape), per
`script eval` über die SSH-Konsole.

Am 26.09.2026:

- Um 14:42:57 stürzte das OVMS beim schnellen Starten und Stoppen von `can log start vfs` ab
  (LoadProhibited im Task „OVMS Events“, Ereignis `ticker.1@canlog`, Firmware 3.3.006-172), bei
  etwa einem von acht Mitschnitt-Durchläufen des Tages (Arbeitsnotiz, Plan-Nachtrag). Marek
  entschied, den Mitschnitt nur noch als experimentellen Knopf mit Rückfrage anzubieten
  (cc9a309, 72c99ff). „Fehler auslesen“ liest seit aeb9b45 keine Zeitangaben mehr mit, die
  UDS-Zeitangaben (`19 06`) gehen über den normalen Poller (609f7bc).
- Um 14:57 löste ein Diagnoseaufruf von Hand, `script eval tpms451.dump()` über SSH, den
  Task-Watchdog „OVMS DukTape“ aus, Neustart um 14:58:22. Die Funktion holt per
  `OvmsCommand.Exec` den letzten Frame aus `re list` und gibt ihn mit `print` aus. Seit dem
  08.08.2026 stand in den Arbeitsnotizen, dass `script eval` mit `OvmsCommand.Exec` über SSH
  hängt (vermutet: Deadlock der verschachtelten Befehlsausführung). `script eval` mit
  `OvmsCommand.Exec('can can1 tx …')`, also ohne Ausgabe, lief am selben Tag rund 20-mal ohne Folgen.
- Um 15:28 wurde der Mitschnitt zu einer einzigen JS-Ausführung umgebaut, damit der eigene Logger
  im `finally` auch bei abgerissener SSH-Sitzung stoppt (0972091). Diese Fassung (`JS_RUN`) reicht
  Ausgaben von `OvmsCommand.Exec` per `print` weiter, also dasselbe Muster. Ihr erster Lauf am Auto
  stand laut Arbeitsnotiz noch aus.

Der Sicherheitsrunde am Abend lag eine interne Abwägung zugrunde; sie ist nicht Teil des Repos
(e3410f6).

## Entscheidung

1. Über SSH führt `script eval` nur Code aus, der keine Ausgabe von `OvmsCommand.Exec`
   weiterreicht. Vor jedem `script eval` wird geprüft, welche Befehle darin laufen. Code, der
   nur rohe Frames per `can can1 tx` sendet und nichts ausgibt, fällt nicht unter die Regel.
2. Das Plugin wird im Web-Editor des OVMS oder über die Metriken (`metrics list v.t.`)
   untersucht; sein Kopfkommentar sagt „Diagnose (Web-Editor): tpms451.dump()“ (b4397fe).
3. Der experimentelle KWP-Mitschnitt bleibt aus: `KWP_CAPTURE_ENABLED = false` in
   `app/src-tauri/src/commands.rs`. `times_report()` antwortet für KWP-Module mit einer Meldung,
   ohne das OVMS anzusprechen, auch wenn `experimental` verlangt ist. Der Knopf „Zeitangaben
   lesen“ ist an KWP-Karten gesperrt und sagt warum; die Rückfrage mit „harmlos fürs Auto“
   entfiel (65ff0ce).
4. UDS-Zeitangaben bleiben: `19 06 <DTC> FF` als gewöhnliche obdii-Anfragen in einer Sitzung
   (609f7bc, [ADR 0003](0003-eine-ssh-sitzung-je-vorgang.md)).
5. Der Mitschnitt-Code bleibt für den Umbau erhalten und getestet: `kwp_times_script()`, eine
   nachgebildete OVMS-Konsole in den Tests von `capture.rs`, Zeilenlänge unter 800 Zeichen
   (f81abf5). Eingeschaltet wird er erst wieder nach einem Umbau auf Konsolenzeilen und einem
   Test am Auto (`BACKLOG.md`).

## Konsequenzen

**Gewinn:** Rohe CAN-Frames und Mitschnitte nutzt die App derzeit gar nicht
(`app/README.md`). Beide Muster, die am 26.09.2026 einen Neustart auslösten, liegen außerhalb
ihres Weges. „Fehler auslesen“, Löschen und die UDS-Zeitangaben laufen ohne Mitschnitt weiter.

**Kosten und Risiken:**

- Die KWP-Module (Kombiinstrument, Schalthebel, Klima, RDKS, SAM, ESP/ABS, Lenkung, Airbag)
  zeigen in der App keine Zeitangaben; beim RDKS fehlt damit auch die Sensor-ID im Zeitblock der
  Fehler U1162 bis U1165. Die eingelernten Sensor-IDs über `21 01` bleiben.
- Die Regel zu `script eval` ist eine Arbeitsregel; für Konsolenarbeit von Hand prüft sie kein
  Test. Im Code steckt das Muster weiter in `JS_RUN`, nur der Schalter hält es vom Auto fern.
- Solange der Mitschnitt über einen CAN-Logger auf der SD-Karte läuft, bleibt der Absturz im
  Logger der Firmware 3.3.006 ein Risiko, auch nach einem Umbau auf Konsolenzeilen.

## Erwogene Alternativen

- **Mitschnitt als experimenteller Knopf mit Rückfrage:** Zwischenstand vom Nachmittag
  (cc9a309, 72c99ff), abends ersetzt, weil die Fassung aus 0972091 genau das Watchdog-Muster
  enthält (65ff0ce, ca350fb).
- **Mitschnitt in einer JS-Ausführung (0972091):** macht das Stoppen des Loggers unabhängig von
  der SSH-Sitzung, nutzt dafür aber Exec-Ausgabe und `print` in `script eval`.
- **Konsolenzeilen statt `script eval` mit Exec-Ausgabe:** vorgesehener Weg für den Umbau
  (`BACKLOG.md`).
- **Ohne CAN-Log:** RE-Werkzeug plus Flusskontrolle mit Blockgröße 1, stückweise; in der
  Arbeitsnotiz vom 26.09.2026 als Alternative festgehalten, ungetestet.

## Neu prüfen, wenn

- der Mitschnitt auf Konsolenzeilen umgebaut und am Auto getestet ist; das Einschalten wird
  dann ein eigenes ADR.
- auf dem Modul eine neuere Firmware als 3.3.006 läuft; dann Logger-Absturz und Exec-Muster
  erneut prüfen.
- der OVMS-Poller Antworten auf `17 xx xx` zuordnet; dann könnten KWP-Zeitangaben den normalen
  Weg nehmen wie die UDS-Zeitangaben.
