# ADR 0010: Den Reifendruck führt das Plugin tpms451.js, „aktuell“ zeigt die App nur bei eingeschalteter Zündung und gültigem Frame

- **Status:** Angenommen
- **Datum:** 26.09.2026 (Grundlage: Deutung der Botschaft 0x2FF als Daimler-TPM_A1 am 24.09.2026)
- **Entschieden von:** Marek (Hinweis an Karte und Plugin als Punkt S5 der Sicherheitsrunde,
  26.09.2026); für den Umbau von Plugin und Karte am selben Tag ist eine eigene Freigabe nicht
  belegt, das Plugin läuft seit dem 26.09.2026 auf Mareks OVMS (b4397fe)
- **Belege:** 304e1e0, e85b801, b4397fe, c3d0712, ff06d2c, fac116a, 7cbfd3a, 433a323, 83dc23b,
  827f2e3, fd67447, e3410f6 (Plan, Sicherheitsrunde S5); `ovms-plugin/tpms451.js`,
  `app/core/src/rdks.rs` (`decode_tpm_a1()`, `tyre_report()`, `RdksState`, `TyreSource`),
  `app/core/src/ovms.rs` (`TYRE_COMMANDS`, `tyres_with()`, `re_list_frame()`, `metric_value()`),
  `app/src/lib/components/TyreCard.svelte`, `app/src/lib/format.ts` (`TYRE_DISCLAIMER`),
  `doc/rdks_451.md`, Iteration-2-Spec vom 16.08.2026, Arbeitsnotizen vom 08.08., 09.08., 14.08.,
  24.09. und 26.09.2026 (lokal)

## Kontext

Das smart-ED-Fahrzeugmodul der OVMS-Firmware liefert keinen Reifendruck, `v.t.pressure` blieb
leer (Arbeitsnotiz 08.08.2026). Das RDKS sendet die Drücke bei eingeschalteter Zündung einmal pro
Sekunde als Botschaft 0x2FF (`doc/rdks_451.md`). Skripte auf dem Modul lesen den Bus nur über Konsolenbefehle
und schreiben Metriken nur mit `metrics set` (Arbeitsnotiz 08.08.2026). Das Plugin `tpms451.js`
(auf dem Modul seit 08.08.2026, im Repo seit 304e1e0) startet deshalb das RE-Werkzeug mit Filter
`1:2ff`, liest alle 10 s den letzten Frame und schreibt `v.t.pressure` und `v.t.alert`.

Seit 09.08.2026 hielt es je Rad den letzten gültigen Wert und setzte für ein nie gesehenes Rad
den Mittelwert der bekannten Räder ein; Anlass war die App Quarz, die bei einer 0 die ganze
Anzeige verwarf (Kopfkommentar in 304e1e0, Arbeitsnotiz 09.08.2026). Ein nicht empfangenes Rad
bekam `v.t.alert` 2. Die Karte der App las ab 16.08.2026 `tpms status`, also genau diese Deutung
(Iteration-2-Spec, e85b801).

Am 24.09.2026 zeigte die Auswertung: 0x2FF ist die Daimler-Botschaft TPM_A1 mit RDKS-Zustand,
Meldung und Lampenbits neben den Drücken (`doc/rdks_451.md`, Arbeitsnotiz). Die Deutung vom
14.08.2026, drei Räder stünden wegen einer falsch gelernten Referenz auf ALERT, war ein Artefakt
des Plugins: ALERT stand für das Byte 0xFF ohne Signal, die gleichen 2,4 bar waren Platzhalter.
Rohframes vom 15.08.2026 ergaben die damalige Ausgabe zeichengenau. Noch am 26.09.2026 zeigten
OVMS-App, Quarz und die Sternwarte auf allen vier Rädern denselben Druck (Arbeitsnotiz).

## Entscheidung

1. **Das Plugin führt den letzten echten Wert.** `tpms451.js` dekodiert TPM_A1. Ein Rad ohne
   Signal behält seinen letzten echten Wert, nach einem OVMS-Neustart aus der persistenten
   Metrik; solange ein Rad nie gesendet hat, bleibt die Druckmetrik unberührt. Erfundene
   Mittelwerte entfallen. `v.t.alert` ist 0 im Normalfall, 1 für Räder ohne Signal bei
   Störungslampe, 2 für alle bei Drucklampe. Hochlauf-Frames (Zustand 15) übernimmt es nicht,
   einen Lampenwechsel meldet es als Benachrichtigung (b4397fe).
2. **Die App deutet selbst, in einer Sitzung.** `tyre_pressures` schickt `re list can1/2ff`,
   `metrics list v.t.pressure`, `metrics list v.t.alert` und `metrics list v.e.on` in einer
   SSH-Sitzung (`TYRE_COMMANDS`, ff06d2c, [ADR 0003](0003-eine-ssh-sitzung-je-vorgang.md)). Den
   Frame dekodiert der Kern (`decode_tpm_a1()`, c3d0712), die Metriken liefern letzten Stand und
   Zündung. Auf den Bus sendet die Karte nichts.
3. **„aktuell“ nur mit Beleg.** Aktuell ist ein Rad, wenn es im letzten Frame gültig ist (Byte
   unter 0xFE), `v.e.on` sicher `yes` meldet und der Frame kein Hochlauf ist; das OVMS behält den
   letzten Frame auch nach Zündung aus (`tyre_report()`). Sonst gilt der letzte bekannte Wert aus
   `v.t.pressure`. „noch kein Signal“ steht nur, wenn ein aktueller Frame das Rad als fehlend
   meldet, ohne aktuellen Frame „kein gespeicherter Wert“; fehlt `v.e.on`, heißt der Zustand
   „Zündzustand unbekannt“ (433a323).
4. **Grün nur für den beobachteten Normalfall.** „normal“ gilt nur für Meldung 0 mit Zustand 6.
   Meldung 6 heißt „vorübergehend nicht verfügbar“, alles andere ohne Störung „nicht deutbar“,
   beide neutral (7cbfd3a). Den Rohframe zeigt ein Tooltip (fac116a).
5. **Der Hinweis steht immer da.** Unter den Rädern, auch ohne Antwort vom OVMS: „Die Anzeige
   ersetzt nicht die Reifendruckkontrolle des Fahrzeugs. Maßgeblich ist die Warnlampe im
   Kombiinstrument.“ Derselbe Satz steht im Kopf des Plugins (827f2e3, S5).

## Konsequenzen

**Gewinn:** Die Karte zeigt nur gemessene Drücke und sagt je Rad, woher der Wert stammt. Die
Deutung liegt im Kern und ist mit echten Frames getestet (c3d0712); vom Plugin braucht die Karte
nur noch den letzten Stand. OVMS-App und Quarz bekommen vier Werte, sobald jedes Rad einmal
gesendet hat.

**Kosten und Risiken:**

- Ohne Plugin gibt es weder Frame noch letzten Stand; bei eingeschalteter Zündung nennt die
  Karte dann das Plugin (433a323).
- Ein letzter bekannter Wert kann alt sein, die Karte nennt kein Alter (`Wheel` in `rdks.rs`).
- Ob `v.e.on` schon mit der Zündung oder erst bei Fahrbereitschaft `yes` meldet, ist am Fahrzeug
  ungeprüft (`doc/rdks_451.md`); im zweiten Fall zeigt die Karte bei eingeschalteter Zündung den
  letzten Stand.
- Die Diagnosefunktion `dump()` des Plugins darf nur im Web-Editor laufen; per `script eval` über
  SSH löste sie am 26.09.2026 einen Watchdog-Neustart aus ([ADR 0004](0004-kein-script-eval-mit-ausgabe.md)).
- Das RE-Werkzeug teilen sich Plugin und Suchläufe nach Steuergeräten: Wer den Filter öffnet,
  stellt ihn danach auf `1:2ff` zurück (Arbeitsnotiz 14.08.2026).

## Erwogene Alternativen

- **`tpms status` lesen** (Iteration-2-Spec, e85b801): ersetzt durch ff06d2c, weil der Befehl nur
  die Deutung des Plugins zeigt (Arbeitsnotiz 24.09.2026); den RDKS-Zustand liefert erst der
  Frame 0x2FF.
- **Mittelwert als Platzhalter** für nie gesehene Räder (Plugin ab 09.08.2026): entfernt mit
  b4397fe, er täuschte Messwerte vor und trug zur falschen Deutung vom 14.08.2026 bei.
- **0 für ein fehlendes Rad** (erste Fassung vom 08.08.2026): Quarz verwarf die ganze Anzeige
  (Arbeitsnotiz 09.08.2026); deshalb bleibt die Druckmetrik bei nie gesehenen Rädern unberührt.
- **DBC-Datei im OVMS:** Das DBC-Framework der Firmware beschreibt nur skalare Metriken, die
  Druckmetrik ist ein Vektor (Arbeitsnotiz 08.08.2026).
- **WiCAN mit MQTT-CAN-Filter:** am 24.09.2026 als Weg zur Reifendruck-Botschaft 0x2FF geprüft,
  technisch machbar, Nutzen gering, weil im Auto ein OVMS steckt (Arbeitsnotiz).

## Neu prüfen, wenn

- am Fahrzeug geklärt ist, wann `v.e.on` auf `yes` steht,
- eine OVMS-Firmware den Reifendruck des 451 selbst liefert.
