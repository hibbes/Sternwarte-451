# ADR 0007: „Fehler auslesen“ fragt bei UDS-Steuergeräten nur bestätigte Fehler ab

- **Status:** Angenommen
- **Datum:** 13.08.2026
- **Entschieden von:** Marek (Freigabe der Iteration-2-Spec am 16.08.2026, die `19 02 08` als
  unveränderten UDS-Zweig festschreibt); umgesetzt nach dem ersten Live-Test am 13.08.2026
- **Belege:** 87a6b82, 74d3bd2, 2100d79, 99dc276, 1537e07;
  `docs/superpowers/specs/2026-08-13-fehlerspeicher-tool-design.md`,
  `docs/superpowers/specs/2026-08-16-fehlerspeicher-iteration2-design.md`;
  `app/src-tauri/src/commands.rs` (`read_requests()`, `report_from()`),
  `app/core/src/dtc.rs` (`decode_status()`, `kwp_status_text()`), `app/core/src/data.rs`
  (`clear_request()`), `app/src/routes/+page.svelte` (`bubble`); `README.md` und
  `doc/steuergeraete_451.md` (Fallstricke), `BACKLOG.md`

## Kontext

Die MVP-Spec vom 13.08.2026 sah zum Lesen `19 02 FF` vor, also alle Einträge. Beim ersten
Live-Test am selben Tag lieferten Batterie, Antrieb und Ladegerät damit 128 Einträge (BMS 16,
CEPC 68, NLG6 44); laut Arbeitsnotiz trug keiner das Bit „bestätigt“ oder „Warnlampe“, alle
hatten Status 0x40 oder 0x50. Diese Bits besagen, dass ein Test im laufenden Zyklus (0x40)
bzw. seit dem letzten Löschen (0x10) noch aussteht. README und `doc/steuergeraete_451.md`
halten die Lehre fest: Echte Fehler tragen das Bit 0x08 „bestätigt“.

Die KWP2000-Module kamen mit Iteration 2 dazu (Spec 16.08.2026, 74d3bd2). Ihr Dienst
`18 02 FF 00` fragt die gespeicherten Einträge mit Statusbyte ab (ISO 14230-3).
`18 02 FF 00` und `18 00 FF 00` lieferten am 20.08.2026 bei den drei damaligen KWP-Modulen
dasselbe (Arbeitsnotiz).

## Entscheidung

„Fehler auslesen“ (`read_all`) schickt je Modul diese Anfragen (`read_requests()`):

- **UDS:** `19 02 08`, Statusmaske 0x08. Die Statusbits verknüpft die App mit der
  Verfügbarkeitsmaske der Antwort (`decode_status()`) und zeigt sie als „bestätigt“,
  „sporadisch“ und „Warnlampe an“.
- **KWP:** `10 81` (Sitzung, die Antwort wertet die App nicht aus), dann `18 02 FF 00`, beim
  RDKS dazu `21 01`. Die App zeigt alle gelieferten Einträge mit Rohstatus und der Deutung
  nach ISO 14230-3 (2100d79: gespeichert, sporadisch, aktuell vorhanden, Warnlampe).

SAM, ESP und Lenkung sind KWP-Module: Sie antworten auf `18 02 FF 00` und lehnen `19 02 08`
ab, ESP und Lenkung mit NRC 0x11, das SAM mit Code 0x80 (99dc276). Dieselben Anfragen nutzt
die Löschsitzung zum frischen Lesen ([ADR 0005](0005-nur-lesen-ab-werk-und-loeschschutz.md)),
alle in einer Sitzung ([ADR 0003](0003-eine-ssh-sitzung-je-vorgang.md)).

## Konsequenzen

**Gewinn:** Bei UDS-Modulen zeigt eine Karte nur, was das Steuergerät selbst als bestätigt
führt. Die Ansicht über vierzehn Module bleibt lesbar.

**Kosten und Risiken:**

- Einmalige, noch unbestätigte Ereignisse bleiben unsichtbar, etwa Einträge mit 0x04
  „vorläufig“ oder 0x20 „seit dem Löschen fehlgeschlagen“ ohne Bit 0x08 (`BACKLOG.md`,
  23.10.2026).
- Gelöscht wird mehr, als die Karte zeigt: `14 FF FF FF` leert den ganzen Speicher eines
  UDS-Moduls (`clear_request()`), verglichen und im Befund gesichert wird nur die Antwort auf
  `19 02 08`. Unbestätigte Einträge verschwinden ohne Spur im Befund.
- Die Protokolle filtern verschieden: KWP-Karten zeigen auch gespeicherte, aktuell nicht
  vorhandene Einträge, UDS-Karten nur bestätigte.
- Die Sprechblase meldet „Alles sauber, kein Eintrag.“, sobald keine Karte Fehler trägt,
  auch wenn kein Modul geantwortet hat (`bubble` in `+page.svelte`).

Den Backlog-Punkt begründet 1537e07 mit dem Vorfall vom 23.10.2026. Dort lieferte `19 02 08`
den bestätigten Eintrag des Ladegeräts; die App zeigte ihn nicht, weil jede Sitzung scheiterte
([ADR 0014](0014-keine-entwarnung-ohne-antwort.md)). Die Lücke für unbestätigte Ereignisse
besteht unabhängig davon.

## Erwogene Alternativen

- **`19 02 FF`, alle Einträge** (MVP-Spec 13.08.2026): nach dem Live-Test ersetzt, weil die
  Liste aus Einträgen mit ausstehenden Tests bestand.
- **Umschalter „alle Einträge“** für eine spätere Iteration (87a6b82, Arbeitsnotiz
  13.08.2026): bis heute nicht gebaut (Stand 23.10.2026).
- **`19 02 2F`:** Ein öffentlicher OVMS-Fork mit eigenem DTC-Befehl liest UDS-Module mit
  dieser breiteren Maske; die Arbeitsnotiz vom 20.08.2026 vermerkt das. Eine Entscheidung
  dazu ist nicht belegt.
- **`19 02 2C` zusätzlich**, getrennt angezeigt als „einmal aufgetreten“: Vorschlag im
  Backlog seit 23.10.2026 (1537e07), offen.

## Neu prüfen, wenn

- der Backlog-Punkt „einmal aufgetretene Fehler zeigen“ angegangen wird: `19 02 2C`
  zusätzlich abfragen, diese Einträge getrennt zeigen und die Statusmaske je Modul beachten
  (die CSHV unterstützt 0x20 nicht),
- ein Fehler nachweislich übersehen wird, weil er unbestätigt war,
- der Befund vor dem Löschen auch unbestätigte Einträge sichern soll.
