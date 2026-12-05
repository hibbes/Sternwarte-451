# Ladeprotokoll Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:test-driven-development. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Jeder Ladevorgang des smart wird auf dem OVMS aufgezeichnet (Plugin `ladelog451.js`, CSV auf der SD-Karte). Die App holt die Dateien auf Knopfdruck, räumt die SD-Karte danach auf und zeigt Ladekurve, Zellverhalten, Temperaturen und den Verlauf der schwachen Zellen.

**Grundlage:** Spec [`2026-12-05-ladeprotokoll-design.md`](../specs/2026-12-05-ladeprotokoll-design.md) (freigegeben 05.12.2026), [ADR 0016](../../adr/0016-ladeprotokoll-ueber-ovms-plugin.md) (Angenommen). Bei Widerspruch gilt die Spec.

**Hintergrund (am 05.12.2026 am Modul und im Quelltext 3.3.006 geprüft):**
- Beim Laden pollt das smart-ED-Modul die 93 Zellspannungen alle 60 s, die 9 Fühler alle 120 s, das Ladegerät alle 3 bis 60 s.
- Netzseite unbrauchbar (`v.c.voltage` 0, `v.c.power` hängt). Nur Akkuseite aufzeichnen.
- `OvmsMetrics.GetValues()` und `VFS.Save({append:true})` gibt es seit 3.2.011 (changes.txt), also in 3.3.006.
- Eine SD-Karte steckt (`vfs ls /sd` zeigte am 05.12.2026 Dateien und `usr/`).
- `vfs ls` zeigt Größen gerundet: `564`, `712.4k`, `2.1M`; Verzeichnisse als `[DIR] … usr/`.
- Die Konsole wiederholt jeden Befehl als Zeile `OVMS# <befehl>` (siehe `core/testdata/ovms_cells_awake_session.txt`).

**Architecture:** Plugin in ES5 für Duktape, reine Logik exportiert und mit Node getestet. Rust-Kern `app/core/src/charge.rs` (Parser, Auswertung) und eine gestaffelte Sitzung in `ovms.rs` über das vorhandene `run_staged()`. Tauri speichert Dateien unter `app_data_dir()/ladung/`. Frontend: Karte `ChargeCard.svelte` mit eigenem SVG.

**Tech Stack:** Duktape-JS (ES5), Node `--test`, Rust (core + Tauri 2), SvelteKit 2 / Svelte 5.

## Global Constraints

- KEINE Geviertstriche oder Halbgeviertstriche als Satz- oder Gedankentrenner in Texten, Code oder Kommentaren. Echte Zahlenbereiche ausgenommen.
- Oberflächentexte mit echten Umlauten, Code-Kommentare wie im Bestand.
- **Plugin nur ES5:** `var`, `function`, keine Pfeilfunktionen, kein `let`/`const`, keine Template-Strings, kein `class`. Ein Test prüft das.
- **Plugin liest nur:** `OvmsMetrics.GetValues`/`Value`. Kein `OvmsCommand.Exec`, kein `metrics set`, kein CAN-Senden, kein `OvmsNotify`, kein Löschen von Dateien ([ADR 0004](../../adr/0004-kein-script-eval-mit-ausgabe.md), [ADR 0016](../../adr/0016-ladeprotokoll-ueber-ovms-plugin.md)).
- **OVMS schonen:** eine SSH-Sitzung je Knopfdruck, keine Polling-Schleifen ([ADR 0003](../../adr/0003-eine-ssh-sitzung-je-vorgang.md)). Höchstens fünf `vfs cat` je Sitzung.
- **Löschen auf der SD-Karte nur nach den drei Bedingungen der Spec** (lokale Kopie, `E`-Zeile, Größe passt), nie eine Datei ohne `E`-Zeile, nie ein Pfad außerhalb von `/sd/usr/sternwarte/ladung/`, Dateinamen nur nach dem Muster `^[0-9]{8}-[0-9]{4}\.csv$`.
- Keine FIN, keine IP-Adressen, keine Heimnetz-Hostnamen, kein Kilometerstand in Code, Tests, Doku. Testdaten für Ladevorgänge sind erfunden ([ADR 0012](../../adr/0012-fahrzeugdaten-bleiben-privat.md)).
- Farbvariablen nie doppelt belegen; nur bestehende Tokens aus `theme.css`.
- Keine neue Abhängigkeit in `package.json` oder `Cargo.toml` ohne Rückfrage.

**Verifikation:**
- Plugin: `cd ~/tpms/sternwarte-451 && node --test ovms-plugin/`
- Core: `cd ~/tpms/sternwarte-451/app/core && cargo test && cargo clippy -- -D warnings`
- Tauri: `cd ~/tpms/sternwarte-451/app/src-tauri && cargo test && cargo build`
- Frontend: `cd ~/tpms/sternwarte-451/app && npm test && npm run build`
- Auf dem Rechner: kein emerge, kein eselect, nichts unter /etc/portage. Fehlende Systembibliotheken melden.

## Dateiformat (Formatversion 1)

Eine Datei je Ladevorgang: `/sd/usr/sternwarte/ladung/JJJJMMTT-HHMM.csv` (UTC-Start). Trenner Komma, Dezimalpunkt, leeres Feld = Metrik ohne Wert. Zeilenende `\n`.

```
K,1,<plugin-version>,<v.c.type>,<v.c.mode>,<nlg6.amps.setpoint>
M,<t>,<soc>,<realsoc>,<U>,<I>,<P_kW>,<kWh>,<zmin_mV>,<zmax_mV>,<zmittel_mV>,<zstreu_mV>,<zelle_min>,<zelle_max>,<tmin>,<tmax>,<nlg6_kuehl>,<nlg6_dose>,<nlg6_dc_hv>,<u12>,<v.c.state>
Z,<t>,<93 Zellspannungen in mV>,<9 Temperaturen in 0,1 °C>
L,<t>,<anzahl verworfener Zeilen>
E,<t>,<v.c.state>,<grund: charging_no|pilot_off>
```

`t` = Unix-Sekunden (UTC). Zellnummern 1-basiert. Beispiel (erfunden):

```
K,1,1.0,type2,standard,12
M,1796474400,41,47.5,351.8,6.0,-2.11,1.62,3723,3772,3757,10.6,62,23,8.6,12.2,5,7,351.1,15.15,charging
```

---

### Task 1: Plugin, reine Logik

**Files:**
- Create: `ovms-plugin/ladelog451.js`
- Create: `ovms-plugin/ladelog451.test.mjs`

Reine Funktionen, alle über `exports` erreichbar, ohne OVMS-Globals aufrufbar:

- `cellStats(volts)` → `{ min, max, mean, sd, minCell, maxCell }` in mV (gerundet, `sd` eine Nachkommastelle), `null` bei leerem oder nicht-numerischem Feld.
- `fileName(date)` → `"20261205-1036.csv"` aus einem `Date` (UTC).
- `lineK(m, version)`, `lineM(t, m)`, `lineZ(t, m)`, `lineL(t, n)`, `lineE(t, state, reason)`; `m` ist das Objekt aus `GetValues`. Fehlende Werte als leeres Feld.
- `step(state, m, t)` → `{ state, lines, flush, close }`. Zustandsmaschine nach Spec:
  - kein Ladevorgang und `v.c.charging` true → neuer Zustand `{ file, lastZ: t, lastFlush: t, offTicks: 0 }`, Zeilen K, M, Z.
  - Ladevorgang und `v.c.charging` true → M; Z, wenn `t - lastZ >= 600` oder `v.b.soc >= 90`.
  - Ladevorgang und `v.c.charging` false → `offTicks + 1`; bei `offTicks >= 2` oder `v.c.pilot` false: Z, E, `close: true`.
  - `flush: true`, wenn `t - lastFlush >= 600` oder `close`.
- `capBuffer(lines, maxBytes)` → `{ lines, dropped }`: verwirft zuerst die ältesten `Z`-Zeilen, dann die ältesten `M`-Zeilen, bis die Summe unter `maxBytes` (65536) liegt; `K` und `E` bleiben.

- [ ] **Step 1: Tests schreiben** (`node:test`, Modul über `createRequire` laden, vorher `globalThis.PubSub = { subscribe() {} }`, `globalThis.OvmsMetrics`, `globalThis.VFS` als Attrappen):
  - `cellStats` mit 93 erfundenen Werten: min/max/Index/Mittel/Streuung stimmen; leeres Feld → `null`.
  - `fileName(new Date(Date.UTC(2026, 11, 5, 10, 36)))` → `20261205-1036.csv`.
  - `lineM` mit fehlender Metrik ergibt leeres Feld an der richtigen Stelle (Feldanzahl 21).
  - `lineZ` hat 1 + 1 + 93 + 9 Felder.
  - `step`: Start, Folgeminute ohne Z, Z nach 600 s, Z jede Minute ab soc 90, Ende nach zwei `false`, Ende sofort bei `pilot` false, `flush` nach 600 s.
  - `capBuffer`: Z vor M verworfen, K/E bleiben, `dropped` zählt.
  - **ES5-Wächter:** Quelltext enthält kein `=>`, kein `` ` ``, kein `\blet\b`, kein `\bconst\b`, kein `\bclass\b`.
  - **Nur-lesen-Wächter:** Quelltext enthält kein `OvmsCommand`, kein `metrics set`, kein `can can`, kein `OvmsNotify`, kein `vfs rm`.
- [ ] **Step 2:** `node --test ovms-plugin/` → FAIL.
- [ ] **Step 3: Implementieren.** Kopfkommentar nach dem Muster von `tpms451.js`: Zweck, Satzarten (Formatversion 1), „liest nur Metriken, sendet nichts“, Netzseite fehlt, Installation (`/store/scripts/lib/ladelog451.js`, `require('lib/ladelog451')` in `ovmsmain.js`, `script reload`), Diagnose nur im Web-Editor. Metrikliste als Konstante `METRICS` (genau die Namen aus dem Dateiformat plus `v.c.charging`, `v.c.pilot`, `v.b.c.voltage`, `v.b.c.temp`).
- [ ] **Step 4:** `node --test ovms-plugin/` → PASS.
- [ ] **Step 5: Commit** `feat(plugin): ladelog451 Logik (Zustandsmaschine, Zeilen, Puffer) mit Tests`

### Task 2: Plugin, Anbindung ans OVMS

**Files:**
- Modify: `ovms-plugin/ladelog451.js`
- Modify: `ovms-plugin/ladelog451.test.mjs`

- [ ] **Step 1: Tests mit Attrappen:** `tick()` ruft `OvmsMetrics.GetValues(METRICS)` genau einmal; schreibt per `VFS.Save` mit `append: true` und Pfad `/sd/usr/sternwarte/ladung/<datei>`; schreibt nicht vor Ablauf von 600 s außer am Ende; bei `fail('volume not mounted')` bleiben die Zeilen im Puffer (gekappt), beim nächsten erfolgreichen Schreiben steht eine `L`-Zeile davor, wenn verworfen wurde; zwei gleichzeitige Schreibvorgänge gibt es nie (Flag `saving`).
- [ ] **Step 2:** FAIL.
- [ ] **Step 3: Implementieren:** `tick()` mit `Math.floor(Date.now() / 1000)`, `step()`, Puffer, `flush()` (Puffer abnehmen, `saving = true`, `VFS.Save({ path, data, append: true, done, fail })`; `fail` legt die Zeilen vorn zurück und kappt). `PubSub.subscribe('ticker.60', tick)`. `exports.status = function () { ... }` gibt Zustand und Puffergröße als Text zurück (nur Web-Editor).
- [ ] **Step 4:** PASS.
- [ ] **Step 5: Commit** `feat(plugin): ladelog451 schreibt je Ladevorgang eine CSV auf die SD-Karte`

### Task 3: Kern, Parser

**Files:**
- Create: `app/core/src/charge.rs`
- Modify: `app/core/src/lib.rs` (`pub mod charge;`)
- Create: `app/core/testdata/charge_complete.csv`, `charge_open.csv`, `charge_gap.csv`, `charge_lost.csv` (erfunden)

Typen (serde `Serialize`, Feldnamen snake_case wie im Bestand):

```rust
pub struct Sample { pub t: i64, pub soc: Option<f32>, pub real_soc: Option<f32>, pub volt: Option<f32>,
    pub amp: Option<f32>, pub kw: Option<f32>, pub kwh: Option<f32>, pub cell_min: Option<u16>,
    pub cell_max: Option<u16>, pub cell_mean: Option<u16>, pub cell_sd: Option<f32>,
    pub min_cell: Option<u8>, pub max_cell: Option<u8>, pub temp_min: Option<f32>, pub temp_max: Option<f32>,
    pub charger_plate: Option<f32>, pub charger_socket: Option<f32>, pub charger_hv: Option<f32>,
    pub v12: Option<f32>, pub state: String }
pub struct CellVector { pub t: i64, pub mv: Vec<u16>, pub temp: Vec<f32> }
pub struct ChargeSession { pub file: String, pub format: u32, pub charge_type: String,
    pub samples: Vec<Sample>, pub vectors: Vec<CellVector>, pub lost: u32,
    pub gaps: Vec<(i64, i64)>, pub closed: Option<(i64, String, String)>, pub problems: Vec<String> }
```

- [ ] **Step 1: Tests:** vollständige Datei → `closed` gesetzt, Anzahl M/Z stimmt; Datei ohne E und mit abgeschnittener letzter Zeile → `closed` None, letzte Zeile ignoriert, kein Fehler; Lücke über 180 s → `gaps`; `L`-Zeile → `lost`; Formatversion 2 → `problems` nennt sie, Rest leer; Z-Zeile mit 92 Zellen → verworfen, `problems` nennt sie.
- [ ] **Step 2:** `cargo test charge` → FAIL.
- [ ] **Step 3:** `pub fn parse_session(file: &str, text: &str) -> ChargeSession` implementieren.
- [ ] **Step 4:** PASS, `cargo clippy -- -D warnings`.
- [ ] **Step 5: Commit** `feat(core): Ladeprotokoll-Dateien lesen (charge.rs)`

### Task 4: Kern, Auswertung

**Files:**
- Modify: `app/core/src/charge.rs`

- `pub fn merge(sessions: Vec<ChargeSession>) -> Vec<ChargeSession>`: nach Startzeit sortiert; folgt eine Datei weniger als 300 s nach dem letzten Messpunkt der vorigen, die vorige aber ohne E-Zeile endet, werden beide zu einem Ladevorgang (Dateinamen beide merken, Lücke eintragen).
- `pub struct Summary { start, minutes, soc_from, soc_to, real_soc_from, real_soc_to, kwh, kw_mean, kw_max, spread_start_mv, spread_50_mv, spread_end_mv, weakest: Vec<(u8, i32)>, temp_max, charger_plate_max, charger_socket_max, closed: bool, files: Vec<String> }`; `pub fn summary(s: &ChargeSession) -> Summary`. Leistung als Betrag von `kw` (Laden negativ). `weakest` = fünf Zellen mit der größten negativen Abweichung vom Mittel im letzten Zellvektor unter 90 % angezeigtem Ladestand (sonst letzter Vektor).
- `pub fn cell_trend(sessions: &[ChargeSession], soc: f32) -> Vec<TrendPoint>`: je Ladevorgang der Zellvektor, dessen Ladestand am nächsten an `soc` liegt (höchstens 5 Punkte daneben, sonst kein Punkt), und je Zelle die Abweichung vom Mittel in mV.

- [ ] **Step 1: Tests** mit den erfundenen Dateien: kWh, Mittel- und Höchstleistung, Spannen, schwächste Zellen (in der Testdatei absichtlich 62, 63, 93 tief), Zusammenführen bei 200 s Abstand, kein Zusammenführen bei 400 s oder wenn die erste Datei eine E-Zeile hat, Trend ohne Punkt, wenn kein Vektor in der Nähe liegt.
- [ ] **Step 2:** FAIL. **Step 3:** implementieren. **Step 4:** PASS + clippy.
- [ ] **Step 5: Commit** `feat(core): Ladevorgänge zusammenfassen, Zelltrend`

### Task 5: Kern, Sitzung „Ladevorgänge holen“

**Files:**
- Modify: `app/core/src/ovms.rs`
- Modify: `app/core/src/charge.rs` (Typen `LocalFile`, `FetchPlan`, `FetchReport`)

- `pub const CHARGE_DIR: &str = "/sd/usr/sternwarte/ladung/";`
- `fn parse_vfs_ls(out: &str) -> Vec<(String, u64)>`: Name und Größe in Byte (Obergrenze der Rundung: `712.4k` → 712.4×1024 aufgerundet, Toleranz in `size_matches`); `[DIR]`-Zeilen und Namen gegen das Muster `^[0-9]{8}-[0-9]{4}\.csv$` verwerfen.
- `fn size_matches(listed: &str, local_bytes: u64) -> bool`: ganze Zahl exakt; `k`/`M` mit der Rundung der Anzeige (eine Nachkommastelle, ±0,05 Einheiten).
- `pub fn fetch_plan(listing: &[(String, String)], local: &[LocalFile]) -> FetchPlan { rm: Vec<String>, cat: Vec<String> }`: `rm` nur, wenn lokal vorhanden UND `size_matches` UND (`closed` ODER die Liste enthält eine jüngere Ladedatei, Vergleich über den Dateinamen `JJJJMMTT-HHMM`); `cat` für fehlende oder lokal offene Dateien, älteste zuerst, höchstens 5.
- `fn split_cat(out: &str, files: &[String]) -> Vec<(String, Option<String>)>`: Abschnitt je `OVMS# vfs cat <pfad>` bis zur nächsten `OVMS# `-Zeile; Fehlermeldung des Moduls (z.B. „Error“) → `None`.
- `fn charge_fetch_with<R>(run: R, local: &[LocalFile]) -> FetchReport` mit `R: FnOnce(&str, &mut NextStage<'_>) -> Result<String, String>`: erste Stufe `vfs ls <CHARGE_DIR>`; sobald die Ausgabe die zweite Prompt-Zeile enthält, `Stage::Last` mit den `vfs rm`- und `vfs cat`-Zeilen aus `fetch_plan`. Zeitgrenze der zweiten Stufe: 20 s + 15 s je `cat`.
- `pub fn charge_fetch(cfg: &OvmsConfig, local: &[LocalFile]) -> FetchReport` über `run_staged(ssh_command(cfg), …)`.
- `FetchReport { available: bool, listed: usize, removed: Vec<String>, fetched: Vec<(String, String)>, failed: Vec<String>, more: bool, note: Option<String> }`. Verzeichnis fehlt (Plugin nie gelaufen) → `available: true`, leer, `note` „Auf der SD-Karte liegen keine Ladevorgänge.“

- [ ] **Step 1: Tests** (falscher Runner wie in den bestehenden `guarded_with`-Tests): `parse_vfs_ls` mit der echten Formatierung (`564`, `712.4k`, `2.1M`, `[DIR]`); fremde Namen und `../x.csv` verworfen; `fetch_plan` löscht eine Datei ohne `closed` nur, wenn eine jüngere gelistet ist, nie die jüngste ohne `closed`, nie bei falscher Größe, nie eine nicht gelistete Datei, höchstens 5 `cat`, `more` gesetzt; zweite Stufe enthält nur Pfade unter `CHARGE_DIR`; `split_cat` trennt zwei Dateien sauber; Sitzungsfehler → `available: false`; Leak-Wächter: keine Zeile der Sitzung enthält `metrics` oder `xse`.
- [ ] **Step 2:** FAIL. **Step 3:** implementieren. **Step 4:** PASS + clippy.
- [ ] **Step 5: Commit** `feat(core): Ladevorgänge in einer gestaffelten Sitzung holen und aufräumen`

### Task 6: Tauri-Befehle und lokale Ablage

**Files:**
- Create: `app/src-tauri/src/ladung.rs`
- Modify: `app/src-tauri/src/commands.rs`, `app/src-tauri/src/main.rs`, `app/src-tauri/src/lib.rs` (falls Module dort stehen)

- `fn ladung_dir(app) -> Result<PathBuf, String>` wie `befund_dir()` (`app_data_dir()/ladung`).
- `fn local_index(dir) -> Vec<LocalFile>`: je CSV Name, Größe, `closed` (über `charge::parse_session`).
- `fn store(dir, name, text) -> Result<(), String>`: Name gegen das Muster prüfen, in `<name>.tmp` schreiben, dann umbenennen. Eine lokale geschlossene Datei wird nie durch eine kürzere ersetzt.
- `#[tauri::command(async)] charge_fetch(host, password) -> ChargeOut`: Index, `ovms::charge_fetch`, speichern, danach alle lokalen Dateien lesen, `merge`, `summary` je Ladevorgang, `cell_trend(…, 80.0)`.
- `#[tauri::command(async)] charge_sessions() -> ChargeOut`: nur lokal, ohne OVMS (für den Start der Karte).
- `ChargeOut { fetch: Option<FetchReport>, sessions: Vec<SessionOut>, trend: Vec<TrendPoint>, problems: Vec<String> }`; `SessionOut` = `Summary` plus Zeitreihen für die Diagramme (Zeit, kW, SoC; je Zellvektor SoC, min, Mittel, max).

- [ ] **Step 1: Tests** mit Temp-Verzeichnis (Muster aus `befund.rs`-Tests): `store` lehnt `../x.csv` ab; `.tmp` bleibt nach Erfolg nicht liegen; geschlossene Datei wird nicht durch kürzere ersetzt; `local_index` erkennt `closed`.
- [ ] **Step 2:** FAIL. **Step 3:** implementieren, Befehle in `generate_handler!` eintragen. **Step 4:** `cargo test && cargo build`.
- [ ] **Step 5: Commit** `feat(app): Ladevorgänge holen und lokal ablegen`

### Task 7: Oberfläche

**Files:**
- Modify: `app/src/lib/types.ts`, `app/src/lib/api.ts`, `app/src/lib/busy.ts`, `app/src/lib/busy.test.mjs`, `app/src/routes/+page.svelte`
- Create: `app/src/lib/charge.ts`, `app/src/lib/charge.test.mjs`, `app/src/lib/components/ChargeCard.svelte`

- `busy.ts`: Schalter `charge`, Text „Hole Ladevorgänge …“, in `+page.svelte` in `busyText({…})` einhängen.
- Knopf „Ladevorgänge“ neben „HV-Akku“ (`disabled={ovmsBusy}`), Funktion `readCharge()` nach dem Muster von `readCells()`. Beim Start einmal `charge_sessions()` (lokal, ohne OVMS).
- `charge.ts` (reine Logik): Dauer und Datum formatieren, `scale(values, height)` und `pathD(points)` für SVG, Zeilen der Liste, Text der Aufräum-Meldung („3 Ladevorgänge geholt, 2 auf dem OVMS aufgeräumt.“), Hinweis bei offenem Ladevorgang („läuft noch oder wurde unterbrochen“).
- `ChargeCard.svelte`: Liste (Datum, Dauer, Ladestand am Anfang und am Ende, kWh, höchste Leistung, Zellspanne am Ende); Klick öffnet Einzelansicht mit zwei SVG-Diagrammen (Leistung und SoC über Zeit; Zellspanne min/Mittel/max über SoC), Tabelle der fünf schwächsten Zellen, Temperaturen (Akku, Ladegerät, Ladesteckdose); Abschnitt „Verlauf bei 80 %“ mit je einer Linie für die drei schwächsten Zellen. Unter den Diagrammen fest: „Gemessen am Akku. Netzseite und Wirkungsgrad liefert das OVMS bei diesem Fahrzeug nicht.“ Lücken als unterbrochene Linie.
- [ ] **Step 1: Tests** in `charge.test.mjs` und `busy.test.mjs` (Text, Reihenfolge, Formatierung, leere Liste, offener Ladevorgang, Lücke erzeugt getrennte Pfade); Textwächter wie in `cells.test.mjs`: keine Geviertstriche, kein „Wirkungsgrad: “ mit Zahl.
- [ ] **Step 2:** `npm test` → FAIL. **Step 3:** implementieren. **Step 4:** `npm test && npm run build`.
- [ ] **Step 5: Commit** `feat(ui): Karte Ladevorgänge mit Ladekurve, Zellspanne und Verlauf`

### Task 8: Doku und Wächter

**Files:**
- Modify: `app/core/src/testdata.rs` (Leak-Test auf die neuen Testdaten ausdehnen: keine `wme`, `odometer`, `vin`, `mybms`)
- Modify: `README.md` (Abschnitt Plugins: `ladelog451.js`, Installation, was es liest, dass die App die SD-Karte aufräumt)
- Modify: `BACKLOG.md` (Erprobung am Auto als offener Punkt)

- [ ] **Step 1:** Leak-Test erweitern, `cargo test`.
- [ ] **Step 2:** README und BACKLOG.
- [ ] **Step 3: Commit** `docs: Ladeprotokoll in README und Backlog, Leak-Test erweitert`
- [ ] **Step 4:** Leak-Scan vor dem Push (FIN, IP-Adressen, Hostnamen, Passwörter), dann `git push -u origin feat/ladeprotokoll`.

### Task 9: Erprobung am Auto (nur mit Mareks OK, nicht automatisch)

- [ ] Plugin aufs Modul bringen: Web-Editor des OVMS nach `/store/scripts/lib/ladelog451.js`; `/store/scripts/ovmsmain.js` um `ladelog451 = require('lib/ladelog451');` ergänzen (wie `tpms451`); `script reload` (lädt auch `tpms451.js` neu). Wer das macht, entscheidet Marek.
- [ ] Im Web-Editor `ladelog451.status()` prüfen.
- [ ] Einen Ladevorgang aufzeichnen; einmal währenddessen „Ladevorgänge“ drücken (offene Datei wird geholt, nicht gelöscht).
- [ ] Nach dem Laden erneut holen, danach ein weiteres Mal: Die Datei muss beim zweiten Mal aufgeräumt werden.
- [ ] `m.monotonic` vorher und nachher vergleichen (kein Neustart durch das Schreiben).
- [ ] Ergebnis als Nachtrag in ADR 0016 und im BACKLOG festhalten; danach Merge nach `feat/rdks` bzw. `main` klären.

## Befunde aus der ersten Erprobung (05.12.2026)

- Beim Laden ohne Zündung sind Zellen, Fühler und Ladegerätwerte veraltet; seit Plugin 1.1 bleiben ihre Felder in
  M leer, und es gibt keine Z-Zeilen (Commit 2e6c247). Task 3 und 7: leere Zellfelder und fehlende Z-Zeilen sind der
  Normalfall, die Karte zeigt dann nur Ladekurve und Leistung.
- `script reload` mitten im Laden beendet die Datei ohne E-Zeile und beginnt eine neue (20261205-1051.csv und
  20261205-1113.csv, Lücke unter 300 s). Task 4: zusammenführen. Task 5: Eine Datei ohne E-Zeile darf die App löschen,
  wenn eine jüngere Datei gelistet ist und die lokale Kopie vollständig ist (Marek: „Ja, die App soll sie löschen
  dürfen“; ADR 0016 Nr. 5 ergänzt).
