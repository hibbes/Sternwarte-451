# ADR 0008: Klartexte gelten je Steuergerät und stehen in eigenen Worten in JSON-Tabellen

- **Status:** Angenommen
- **Datum:** 26.09.2026 (Grundlage: Klartext-Strategie der Spec vom 13.08.2026)
- **Entschieden von:** Marek (Klartext-Strategie der freigegebenen Spec, 13.08.2026); die Regel
  je Steuergerät entstand bei der Umsetzung, eine eigene Freigabe dafür ist nicht belegt
- **Belege:** 1a0c2f8, 69f476c, 698eaec, b3bf8fa, 8f8bf03, 707f067, 71080f9, 99dc276;
  `app/core/data/*.json`, `app/core/src/data.rs` (`has_ecu_codes()`, `ecu_desc()`),
  `app/src-tauri/src/commands.rs` (`to_fault()`, `to_fault_kwp()`),
  `app/src/lib/components/FaultRow.svelte`;
  Spec `docs/superpowers/specs/2026-08-13-fehlerspeicher-tool-design.md`

## Kontext

Die Spec vom 13.08.2026 legt fest: Rohcode und Status zeigt die App immer. Die Bedeutung
kommt in drei Stufen: genormte Codes mit eigenem kurzem Text, eine eigene, community-pflegbare
Tabelle für smart-451-Codes, sonst ein ehrlicher Hinweis. Die proprietäre Xentry/DAS-Datenbank
wird nie kopiert oder mitgeliefert (Lizenz, Urheberrecht).

Umgesetzt wurden `obd_codes.json` mit 168 genormten Codes (69f476c, 13.08.2026) und
`smart_codes.json` mit 828 smart-451-Codes in eigenen Worten (698eaec, 20.08.2026),
Schlüssel ist der volle Code mit Subcode (UDS `B1F6716`, KWP `B1088`).

Am 26.09.2026 zeigte sich, dass derselbe Code je Steuergerät Verschiedenes bedeutet. C1502
ist in der Lenkung die fehlende ESP-Botschaft 0x300, im ESP eine beschädigte
Variantencodierung; zwölf Codes stehen in den Listen von ESP und Lenkung zugleich (707f067).
B1101 ist in der Klima der PTC-Temperatursensor, im Kombiinstrument der abgeschaltete
CAN-C-Bus (71080f9). Eine gemeinsame Tabelle trifft dann den Text eines anderen Moduls.

## Entscheidung

- **Tabellen je Steuergerät.** Modulbezogene Texte stehen in `app/core/data/ecu_codes.json`,
  je Modul eine Tabelle, Schlüssel ist `key` aus `ecus.json` (b3bf8fa). Stand 23.10.2026:
  `rdks` 4, `sam` 46, `esp` 111, `eps` 20, `ki` 30 Codes.
- **Eigene Tabelle schlägt global.** Ein KWP-Modul mit `key` und eigener Tabelle
  (`has_ecu_codes()`) zeigt nur Texte daraus. Fehlt ein Code, steht „Herstellerspezifisch,
  Bedeutung für dieses Steuergerät nicht hinterlegt.“ (`ECU_UNKNOWN` in `to_fault_kwp()`).
  Fürs RDKS galt die Regel seit 8f8bf03, 707f067 verallgemeinerte sie und führte den
  Hinweistext ein.
- **Übrige Module** greifen erst auf `smart_codes.json`, dann auf `obd_codes.json` zurück:
  Klima, Schalthebel, der Airbag (hat einen `key`, aber keine Tabelle) und alle UDS-Module
  (`to_fault()`, smart per vollem Code mit Subcode, generisch per Basiscode). Ohne jeden Text
  zeigt die Karte „Herstellerspezifisch, Klartext nur in Xentry.“ (`FaultRow.svelte`).
- **Code und Status stehen immer auf der Karte**, mit oder ohne Klartext: bei UDS der Code mit
  Fehlerart und die Statuschips, bei KWP Code, Daimler-Schreibweise und „Status NN“ mit
  Deutung.
- **Eigene Worte.** Die smart-451-Texte in `smart_codes.json` und `ecu_codes.json` sind
  Paraphrasen einer lokal gehaltenen Codeliste, die Liste bleibt außerhalb des Repos;
  698eaec und 707f067 halten fest, dass kein Text wörtlich übernommen ist. Welcher
  Abschnitt zu welcher Adresse gehört, belegt die Tabelle `DTC_data[]` eines öffentlichen
  OVMS-Forks, gestützt durch echte Antworten vom 26.09.2026 (`doc/steuergeraete_451.md`).
- **JSON getrennt vom Code.** Dieselben Tabellen kann später ein OVMS-Plugin nutzen (Spec
  13.08.2026, `app/README.md`).

## Konsequenzen

**Gewinn:** Ein Text passt zu dem Steuergerät, das den Code meldet. Fehlt ein Text, sagt die
Karte das offen, Rohcode und Status bleiben lesbar. Texte lassen sich in den JSON-Dateien
pflegen, ohne Code anzufassen.

**Kosten und Risiken:**

- Die Regel steckt nur im KWP-Pfad: `to_fault()` für UDS fragt `has_ecu_codes()` nicht ab.
  Bekommt ein UDS-Modul eine eigene Tabelle, braucht `to_fault()` dieselbe Verzweigung.
- Module ohne eigene Tabelle können einen gleichlautenden Code eines anderen Moduls erben.
  71080f9 fand unter Klima, Kombiinstrument und Schalthebel nur B1101 als Kollision; für den
  Airbag ist eine solche Prüfung nicht belegt.
- Die Tabellen werden beim Bauen eingebunden (`include_str!` in `data.rs`); jede
  Textänderung braucht einen neuen Build der App.
- Die Deutungen beruhen laut README auf Reverse Engineering und offenen Quellen und können
  falsch sein („Experimentell, ohne Gewähr“).
- Bei UDS steht das rohe Statusbyte nur im Befund (`status_roh`), die Karte zeigt die
  gedeuteten Bits.

## Erwogene Alternativen

- **Xentry/DAS-Klartexte mitliefern:** ausgeschlossen in der Spec vom 13.08.2026.
- **Klartexte per CBF-Extraktion** aus einer legal beschafften 451-Diagnosedatei: Die Spec der
  Iteration 2 nennt den Weg, die Arbeitsnotiz vom 20.08.2026 belegt die Werkzeugkette an der
  Datei eines anderen Modells. Nicht weiterverfolgt, weil die Codeliste als Tabelle vorlag.
- **Eine globale Tabelle für alle Module** (698eaec): für Module mit eigener Tabelle am
  26.09.2026 wegen der Kollisionen abgelöst.
- **Rückfall auf globale Texte, wenn die eigene Tabelle einen Code nicht kennt:** in 707f067
  verworfen. Das RDKS zeigte bis dahin „RDKS-Fehler, Bedeutung nicht öffentlich
  dokumentiert.“

## Neu prüfen, wenn

- das OVMS-Plugin mit derselben Dekodier-Logik entsteht (Roadmap in `app/README.md`),
- ein UDS-Modul oder der Airbag eine eigene Tabelle bekommt,
- eine legal beschaffte 451-Diagnosedatei Herstellertexte zum Abgleich liefert.
