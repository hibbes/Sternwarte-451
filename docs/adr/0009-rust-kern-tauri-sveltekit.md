# ADR 0009: Die Logik liegt in einem Rust-Kern ohne GUI-Abhängigkeiten, Tauri 2 und SvelteKit bilden Hülle und Oberfläche

- **Status:** Angenommen
- **Datum:** 13.08.2026 (Aufteilung und eingebettete Oberfläche); Testaufbau mit Attrappen und
  echten Mitschnitten ausgebaut am 26.09.2026
- **Entschieden von:** Marek (Freigabe der Spezifikation mit „passt“, 13.08.2026); die eigene
  Crate für den Kern entstand bei der Umsetzung desselben Tages, eine eigene Freigabe dafür ist
  nicht belegt
- **Belege:** 1260b23 und b07633f (`docs/superpowers/specs/2026-08-13-fehlerspeicher-tool-design.md`),
  0afd67d (Plan MVP), c924d97, d921606, 479b28e, 0c3cb47, 76877b6, 98ac6bb, 2ce0bb1, 466e08f,
  0140e57, 0d18b28, f100aef, 1537e07, f4db5c2; `app/core/Cargo.toml`, `app/core/src/ovms.rs` (`session_with()`,
  `tyres_with()` und weitere `…_with()`), `app/core/testdata/`, `app/src-tauri/src/commands.rs`
  (Trait `Bus` und Attrappen), `app/src-tauri/tauri.conf.json`, `app/src/routes/+layout.ts`,
  `app/tests/`, `app/README.md`, Iteration-2-Spec vom 16.08.2026, `BACKLOG.md`, Arbeitsnotiz vom
  13.08.2026 (lokal)

## Kontext

Die Spezifikation vom 13.08.2026 beschreibt eine Desktop-App, die per SSH mit dem OVMS spricht
([ADR 0001](0001-ovms-als-diagnoseschnittstelle.md)) und Fehlerspeicher lesbar macht. Sie wählt
Tauri 2 mit SvelteKit 2, Svelte 5, Vite 6 und `adapter-static` und legt die Arbeitsteilung als
„Ansatz 1: Rust-Backend macht alles“ fest: Rust übernimmt SSH, Antwort-Parsing und Dekodierung,
Svelte Darstellung und Bedienung. Dekodierung und JSON-Tabellen sollen später auch einem
OVMS-Geräte-Plugin dienen (zweites Lieferstück). Getestet wird laut Spec mit Rust-Unit-Tests,
„komplett offline pruefbar“, dazu live am wachen Auto.

Der Plan vom selben Tag (0afd67d) legte `dtc.rs`, `ovms.rs` und `data.rs` in die Tauri-Crate.
Auf dem Linux-Entwicklungsrechner fehlte aber noch `webkit2gtk-4.1`, gegen das Tauri unter Linux
baut; es kompilierte im Hintergrund (c924d97, Arbeitsnotiz). Die Tauri-Crate ließ sich dort so
lange weder bauen noch testen, ihr erster Build lief auf einem Mac (d921606). Die direkt
gestartete Debug-Binary blieb außerdem leer, weil sie den Vite-Entwicklungsserver suchte
(479b28e). Die Iteration-2-Spec vom 16.08.2026 baut gegen reale Mitschnitte, weil das Auto nicht
am Bus war, und verschiebt den Check am Auto.

## Entscheidung

1. **Kern ohne GUI.** Die Crate `sternwarte451-core` in `app/core/` hängt nur an `serde` und
   `serde_json` (c924d97). Sie enthält die Logik: `dtc.rs`, `ovms.rs` (SSH-Aufruf, Sitzungen,
   Parser der Konsolenausgabe), `data.rs`, `times.rs`, `rdks.rs`, `capture.rs`, seit f4db5c2
   `cells.rs`. Die
   JSON-Tabellen liegen in `app/core/data/` und sind per `include_str!` eingebaut.
2. **Tauri-2-Hülle.** `app/src-tauri/` bindet den Kern als Pfadabhängigkeit ein und hält, was
   die Desktop-App braucht: Befehle mit serialisierbaren Ausgaben (`commands.rs`), lokale
   Konfiguration (`config.rs`), Befund (`befund.rs`). Befehle, die das OVMS ansprechen, laufen im
   Hintergrund ([ADR 0003](0003-eine-ssh-sitzung-je-vorgang.md)).
3. **Statisch eingebettete Oberfläche.** `+layout.ts` setzt `prerender = true`, Tauri lädt das
   gebaute Verzeichnis `build/` (`frontendDist`) ohne Entwicklungsserver (479b28e). Die
   Oberfläche erreicht den Kern nur über `invoke` (`src/lib/api.ts`); `src/lib/types.ts` spiegelt
   die Rust-Typen von Hand.
4. **Austauschbare Sitzungs-Runner.** Jede Sitzungsfunktion des Kerns (`session()`,
   `guarded_session()`, `read_times_uds()`, `read_times_kwp()`, `tyre_pressures()`, seit
   f4db5c2 `cell_values()`) hat einen
   Kern `…_with`, der statt SSH einen Runner bekommt (76877b6); die Einzelanfrage `request()`
   prüfen die Tests über ihren Parser `parse_ovms_output()`. In der Tauri-Crate trennt der Trait
   `Bus` den Ablauf vom Transport, die Attrappen zählen Sitzungen und spielen Antworten ab
   (98ac6bb, 2ce0bb1).
5. **Echte Mitschnitte als Testdaten.** Die Tests nutzen echte Ausgaben der OVMS-Konsole, etwa
   die Mehrbefehls-Sitzungen vom 26.09.2026 in `app/core/testdata/` und `testdata.rs` (466e08f).
   Ein Test hält sie frei von Kilometerstand-Metrik, FIN, FIN-Botschaften und `1A 87`-Antworten
   (0d18b28, [ADR 0012](0012-fahrzeugdaten-bleiben-privat.md)).
6. **Oberfläche im headless Chrome.** `npm test` prüft die reinen Anzeige-Helfer mit Node ohne
   Zusatzpakete (0c3cb47). `npm run test:ui` lädt die gebaute Seite in einem headless Chrome,
   ersetzt Tauri durch `tests/ui-mock.js` mit Szenarien und prüft Sperren, Ladeanzeige,
   Rückfragen und Meldungen (0140e57). Stand 23.10.2026 (HEAD f4db5c2): 197 Tests im Kern, 73 in
   der Tauri-Crate, 119 Node-Tests, 29 Oberflächentests (gezählt nach `#[test]` bzw. `test(`).

## Konsequenzen

**Gewinn:** `cargo test` im Kern läuft ohne WebKit und schnell (`app/README.md`, „Bauen“).
Abläufe über mehrere Befehle, etwa Lese- und Löschsitzung, sind ohne Auto prüfbar, mit Antworten,
die das Auto wirklich gegeben hat; 98ac6bb meldet 13 gezielte Mutationen, alle gefangen. Kern und
Tabellen bleiben für ein Geräte-Plugin oder eine andere Hülle nutzbar.

**Kosten und Risiken:**

- Die Attrappe der Oberfläche liefert eigene Daten. Am 26.09.2026 verdeckte sie so einen
  Fehler: Sie schrieb schon „Ladegerät (NLG6)“, `ecus.json` noch „Ladegeraet“ (f100aef).
- Den echten Transport (`ssh`, `sshpass`, Verhalten der Konsole,
  [ADR 0002](0002-ssh-transport-mit-sshpass.md)) prüft erst der Live-Test; die Zeitgrenzen sind
  mit Ersatzprozessen getestet ([ADR 0003](0003-eine-ssh-sitzung-je-vorgang.md)).
- Der Oberflächentest läuft in Chrome, die App unter Linux in WebKitGTK. Die Doppelklick-Sperre
  der Löschrückfrage ist bisher nur in Chrome geprüft (`BACKLOG.md`, Stand 23.10.2026).

## Erwogene Alternativen

- **Logik in der Tauri-Crate** (Plan vom 13.08.2026): abgelöst durch c924d97, weil diese Crate
  ohne WebKit weder baut noch testet.
- **Oberfläche mit SPA-Fallback und Entwicklungsserver** (`fallback: 'index.html'` und `devUrl`
  im Plan): Die Debug-Binary blieb leer; ersetzt durch Prerender und eingebettetes `build/`
  (479b28e).
- **Natives Rust-SSH (`russh`):** in der Spec als späterer Ersatz für System-`ssh` vorgesehen,
  für die Weitergabe auf andere Plattformen; bisher nicht gebaut (Roadmap in `app/README.md`).
- **OVMS-Geräte-Plugin:** laut Spec das zweite Lieferstück, ohne Laptop nutzbar; vertagt.
- Die Spec nennt den gewählten Weg „Ansatz 1“; weitere Ansätze aus dem Brainstorming sind
  schriftlich nicht festgehalten.

## Neu prüfen, wenn

- die App weitergegeben werden soll (Packaging, natives SSH, andere Betriebssysteme),
- das Geräte-Plugin angegangen wird und die Dekodierung auch auf dem OVMS laufen muss,
- Rust-Typen und `types.ts` nachweislich auseinanderlaufen.
