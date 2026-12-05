# ADR 0003: Eine SSH-Sitzung je Vorgang und eine OVMS-Abfrage zur Zeit

- **Status:** Angenommen
- **Datum:** 26.09.2026
- **Entschieden von:** Marek
- **Belege:** 6224e79 (Plan, Global Constraints „OVMS schonen“), 205cb55 (Plan, Sicherheitsrunde S0), 76877b6, 90015fb, b07aee7, 7c6729b, 72c99ff, 832c59c, 7b20c43, b30fd6a, 0140e57, ff06d2c, 466e08f, 2ce0bb1, 5a012b4, fedd3a5, f4db5c2, `docs/superpowers/plans/2026-09-26-rdks-erweiterung.md`, `app/core/src/ovms.rs` (`run_with_timeout()`, `kill_group()`, `script_stdin()`, `input_lines()`, `script_timeout()`, `session()`, `results_from_session()`, `guarded_session()`, `guarded_total()`), `app/src-tauri/src/commands.rs` (`#[tauri::command(async)]`, `read_all_with()`), `app/src/routes/+page.svelte` (`ovmsBusy`), `app/src/lib/busy.ts` (`busyText()`), `BACKLOG.md`, Arbeitsnotizen vom 26.09. und 23.10.2026 (lokal)

## Kontext

Bis zum 26.09.2026 meldete sich die App für jede OVMS-Anfrage neu an: „Fehler auslesen“
öffnete rund 21 Anmeldungen nacheinander (2ce0bb1), „Zeitangaben lesen“ beim RDKS im
experimentellen Modus bis zu fünf (832c59c). Die Tauri-Befehle liefen synchron im Hauptthread.

Am 26.09.2026 zeigten sich drei Probleme:

- Gegen 11:30 Uhr fragte ein Beobachtungsskript außerhalb der App während der Radzuordnung etwa
  alle 3 s mit neuer SSH-Anmeldung `re list can1/2ff` ab, rund 200 Anmeldungen in 10 Minuten,
  dazu lief ein CAN-Mitschnitt auf der SD-Karte. SSH und Weboberfläche des Moduls hingen, Ping
  ging weiter (Arbeitsnotiz); Plan und Code-Kommentare führen den Vorfall als Absturz, die
  Arbeitsnotiz zählt ihn als einen der drei Neustarts des Tages.
- Beim Auslesen blockierte die App ihren Hauptthread, der Wayland-Compositor trennte sie
  (broken pipe, b07aee7).
- Stürzt das Modul mitten in einer Sitzung ab, hätte ssh bis zum TCP-Keepalive gewartet, also
  Stunden, während `read_all` die Oberfläche blockiert (90015fb).

Der RDKS-Plan vom selben Tag legte als Regel „OVMS schonen“ fest: mehrere Befehle immer in
einer Sitzung über stdin bündeln, Sitzungen nur nacheinander und ohne Polling-Schleifen
(6224e79). Der Plan der Sicherheitsrunde, die Marek am selben Tag entschied, setzt den Umbau
als Punkt S0 vor alle anderen (205cb55).

## Entscheidung

1. **Eine Sitzung je Knopfdruck.** „Fehler auslesen“ schickt alle Anfragen als Befehlsliste in
   einer Sitzung (`read_all_with()` über `ovms::session()`, 2ce0bb1). „Fehler löschen“ und
   „Alle Fehler löschen“ laufen als gestaffelte Sitzung: Geschwindigkeit, frisches Nachlesen,
   zweite Geschwindigkeitsmessung, Löschbefehle, Nachlesen (`guarded_session()`, 2ce0bb1,
   5a012b4). „Zeitangaben lesen“ fragt nur die Codes der Karte ab und liest die Fehler nicht neu
   (832c59c). „Reifendruck“ liest vier Befehle in einer Sitzung (ff06d2c), „HV-Akku“ ebenso
   (`cell_values()`, f4db5c2). Der Verbindungstest schickt eine einzelne Anfrage `3E 00` als
   Kommandoargument (`test_connection()`).
2. **Befehle über stdin.** Je Befehl eine Zeile, am Ende `exit` (`script_stdin()`). Eine Zeile
   mit Zeilenumbruch lehnt `input_lines()` ab, sie würde einen weiteren Befehl einschleusen
   (76877b6).
3. **Zuordnung über die Kopfzeile.** `results_from_session()` ordnet jede Antwort über
   `<tx>[<rx>] <Anfrage>:` zu, auch ERROR-Zeilen; fehlt die Kopfzeile, meldet die Funktion für
   diese Anfrage einen Fehler (466e08f).
4. **Harte Zeitgrenze.** Einzelanfrage 25 s, Sitzung 60 s oder, bei vielen Befehlen, 20 s plus
   4 s je Befehl, je nachdem, was größer ist (`script_timeout()`), Löschsitzung die Summe aller
   Stufen (`guarded_total()`, fedd3a5). Danach beendet `kill_group()` die ganze Prozessgruppe aus sshpass und ssh (b07aee7). Zusätzlich gibt
   ssh nach rund 20 s Stille auf ([ADR 0002](0002-ssh-transport-mit-sshpass.md)).
5. **Im Hintergrund.** Alle Tauri-Befehle, die das OVMS ansprechen, tragen
   `#[tauri::command(async)]` (b07aee7); das Fenster bleibt bedienbar.
6. **Eine Abfrage zur Zeit.** Die Oberfläche leitet die Sperre `ovmsBusy` aus dem Text der
   Ladeanzeige ab (`busyText()`, b30fd6a). Es zählen Auslesen, Löschen, Zeitangaben, Reifendruck,
   Zellwerte (seit f4db5c2) und die Verbindungstests beim Start und im Einstellungsdialog
   (7b20c43). Jede Funktion prüft `ovmsBusy` selbst und setzt ihren Schalter im `finally` zurück (0140e57). Abfragen gehen nur
   von einem Knopfdruck oder dem Verbindungstest beim Start aus (7c6729b).

## Konsequenzen

**Gewinn:** Ein Knopfdruck kostet höchstens eine Anmeldung, ein hängendes Modul höchstens die
Zeitgrenze, und die Ladeanzeige zeigt, was läuft. Tests zählen die Sitzungen
(`read_all_reads_every_module_in_one_session` und die Löschtests in `commands.rs`); ein
Oberflächentest prüft, dass „Ja, löschen“ gesperrt bleibt, solange der Reifendruck gelesen wird
(`app/tests/ui-smoke.test.mjs`).

**Kosten und Risiken:**

- Bricht eine Sitzung ab, fehlen alle ihre Antworten; `session()` trägt dann bei jeder Anfrage
  den Fehler ein. Deshalb wächst die Zeitgrenze mit der Zahl der Befehle.
- Die Sperre wirkt nur in der Oberfläche. Das Backend hat keine eigene, und Sitzungen von
  außerhalb der App (OVMS-Konsole im Terminal oder in der iOS-App Quarz, Weboberfläche) erfasst sie nicht.
- Der Live-Test steht noch aus (`BACKLOG.md`, Stand 23.10.2026): Arbeitet die Konsole 21
  obdii-Zeilen in einer Sitzung sauber ab, kommt `metrics list v.p.speed` rechtzeitig, und wie
  verhält sich „Alle Fehler löschen“ am Auto? Einzelne Module löschte Marek am 23.10.2026 per
  App (Arbeitsnotiz).

## Erwogene Alternativen

- **Je Anfrage eine Anmeldung:** Stand bis 26.09.2026, ersetzt wegen der Last durch Anmeldeserien
  (Plan, S0).
- **Mehrere Sitzungen je Knopfdruck:** `read_times` las die Fehler vor den Zeitangaben neu, je
  Anfrage eine Sitzung (bis 832c59c). Ersetzt; außerdem verschwand so eine schon gelesene
  Fehlerliste, wenn das Modul inzwischen schwieg.
- **Synchrone Tauri-Befehle:** bis b07aee7, blockierten das Fenster.

## Neu prüfen, wenn

- der Live-Test der Lösch- und Lesesitzung (`BACKLOG.md`) zeigt, dass die Konsole lange
  Befehlslisten nicht sauber abarbeitet.
- die App eine laufende Anzeige bekommen soll; dann sind Takt und Dauer der Sitzungen neu zu
  entscheiden.
- eine neuere Firmware als 3.3.006 Anmeldeserien nachweislich verträgt.

## Nachträge

- **23.10.2026** (Marek, Bauschritt 2; f913ae9): Verbindungstest und Dashboard lesen in EINER
  Sitzung sechs Metriken (`STATUS_COMMANDS`, `vehicle_status()` in `app/core/src/ovms.rs`).
  `test_connection()` sendet dabei nichts mehr auf den CAN-Bus; vorher schickte er `3E00` an das
  BMS, das bei schlafendem Bus als Sendefehler endete. Beim Start liefert damit eine Sitzung
  Verbindungszustand und Dashboard. Scheitert sie, ordnet die App den SSH-Fehler ein (Name nicht
  auflösbar, keine Antwort im Netz, Gerät lehnt SSH ab, Anmeldung abgelehnt, Zeitüberschreitung,
  `sshpass` fehlt), siehe [ADR 0014](0014-keine-entwarnung-ohne-antwort.md) und
  [ADR 0015](0015-ovms-ueber-mdns-namen.md).
