# Reifendruckkontrolle (RDKS) des smart 451 ED

Stand 26.09.2026. Alles hier ist an einem smart 451 electric drive (etwa 2014, RDKS ab Werk)
gemessen oder ausdrücklich als Deutung gekennzeichnet.

## Hardware

- Vier Radsensoren (Schrader, 433,92 MHz, im Ventil), senden nur rollend regelmäßig, im Stand
  nur bei deutlicher Druckänderung (etwa einmal pro Minute beim Aufpumpen).
- Steuergerät **N88**, Hersteller laut Identifikation **Schrader** (Lieferantenkennung 0x6B),
  Teilenummer **A 000 900 22 04**. Es läuft nur bei eingeschalteter Zündung (Klemme 15).

## Broadcast 0x2FF (Daimler TPM_A1)

Einmal pro Sekunde bei Zündung an, zusätzlich sofort bei Änderung. Kein Zähler, keine
Prüfsumme. Bitreihenfolge nach den Daimler-Katalogen: Offset 0 = Bit 7 von Byte 0.

| Byte | Bits | Bedeutung | beobachtet |
|---|---|---|---|
| 0 | 7..4 | Meldungsanforderung (0 keine, 5 Fehler, 6 vorübergehend nicht verfügbar, 15 ungültig) | 0 normal, 6 nach langer Standzeit, 5 bei Störung |
| 0 | 3..0 | Zustand (6 aktiv, 5 Störung, 15 ungültig) | 6 normal, 15 im Warmstart-Frame, 5 bei Störung |
| 1 | 5 | Störungslampe anfordern | nur bei der Störung am 08.08.2026 gesetzt |
| 1 | 3 | Druckverlustlampe anfordern | bisher nie gesetzt |
| 1 | 2..0 | Warnstufe | immer 0 |
| 2 | | Radkennungen (Low-Line-System: 0) | immer 0x04 |
| 3 | | **vorne links**, 2,5 kPa je Schritt, 0xFF = kein Signal | |
| 4 | | **vorne rechts** | |
| 5 | | **hinten links** | |
| 6 | | **hinten rechts** | |
| 7 | | Reserverad: 0xFE keine Anzeige, 0xFF ungültig | |

Typische Frames:
- `06 c0 04 xx xx xx xx fe` Normalbetrieb.
- `66 c0 04 ff ff ff ff fe` erster Frame nach Stunden Standzeit, danach füllen sich die Räder
  beim Fahren (hinten links meist zuletzt, bis etwa 5 Minuten).
- `0f c0 04 ff ff ff ff ff` Warmstart-Frame, wenige Millisekunden später kommen die gespeicherten
  Drücke zurück. Das RDKS hält die Drücke nach Zündung aus etwa 16 bis 20 Minuten.
- `55 e0 04 66 64 ff ff fe` Störung mit Lampe (08.08.2026): beide Hinterräder ohne Signal.

Die Radzuordnung der Bytes 3 bis 6 ist am 26.09.2026 bestätigt: Beim Aufpumpen einzelner Räder
in der Reihenfolge hinten links, hinten rechts, vorne rechts, vorne links erschien der Wert
jeweils in Byte 5, 6, 4, 3.

Quellen der Deutung: Daimler-Botschaftskataloge W203/W204 (rnd-ash/MBUX-Port, `203_b.txt` und
`204/BODY_BUS.txt`), bestätigt durch die Wertetabellen und das Verhalten am Fahrzeug. Die Bits
b1 Bit 7 und b2 Bit 2 sind in keinem Katalog belegt; der 451 sendet eine eigene Variante.

## Reifendruck-Karte der App

Die App liest in einer SSH-Sitzung `re list can1/2ff` (den letzten 0x2FF-Frame, den das vom
Plugin gestartete RE-Werkzeug vorhält), `metrics list v.t.pressure`, `metrics list v.t.alert`
und `metrics list v.e.on`. Sie sendet dabei nichts auf den Bus.

Zustandszeile über den Rädern, in dieser Reihenfolge geprüft:

| Bedingung | Anzeige |
|---|---|
| `v.e.on` fehlt oder leer | Zündzustand unbekannt (Metrik v.e.on fehlt) |
| `v.e.on` = `no` | Zündung aus oder nicht fahrbereit |
| kein lesbarer 0x2FF-Frame | keine RDKS-Botschaft empfangen (Plugin tpms451 geladen?) |
| Zustand 15 | Hochlauf |
| b1 Bit 3 (Drucklampe) | Druckverlust, Warnlampe angefordert |
| b1 Bit 5 (Störungslampe) | Störung, Warnlampe angefordert |
| Zustand oder Meldung 5 ohne Lampe | Störung gemeldet, keine Warnlampe |
| Meldung 6 | vorübergehend nicht verfügbar (meist nach langer Standzeit) |
| Meldung 0 und Zustand 6 | normal |
| sonst (etwa Meldung 15) | nicht deutbar (Rohframe im Tooltip) |

Bei den beiden Zündzuständen hängt die Zeile ": letzter bekannter Stand" an, wenn mindestens ein
Rad einen solchen Wert hat.

Je Rad gilt der Druck aus dem Frame nur dann als **aktuell**, wenn das Byte gültig ist (unter
0xFE) und die Zündung sicher an ist (`v.e.on` = `yes`): Das OVMS behält den letzten Frame auch
nach Zündung aus. Sonst zeigt die Karte den **letzten bekannten Wert** aus `v.t.pressure` (echte
Werte des Plugins, Einheit bar, psi oder kPa). Ohne diesen steht "noch kein Signal (Sensoren
senden erst beim Fahren)" nur, wenn der aktuelle Frame das Rad als fehlend meldet; ohne
aktuellen Frame (Zündung aus oder unbekannt, Hochlauf, kein Frame) steht "kein gespeicherter
Wert", denn dann gibt es keinen Beleg über den Sensor. Rot markiert ist ein Rad bei aktuellem Frame nach denselben Regeln wie im Plugin
(Drucklampe: alle Räder, Störungslampe: die Räder ohne Signal), sonst nach `v.t.alert`.

Noch nicht am Fahrzeug geprüft: ob `v.e.on` beim 451 ED schon bei Zündung an oder erst bei
Fahrbereitschaft auf `yes` steht. Im zweiten Fall zeigt die Karte bei Zündung an ohne
Fahrbereitschaft den letzten bekannten Stand statt aktueller Werte.

## Diagnose des N88

Anfrage **0x6B8**, Antwort **0x4F8**, KWP2000 über ISO-TP. Nur bei Zündung an; bei Zündung aus
kommt keine Antwort.

| Anfrage | Antwort | Bedeutung |
|---|---|---|
| `3E 01` | `7E` | Tester anwesend |
| `10 81` / `10 92` | `50 81` / `50 92` | Standard- bzw. erweiterte Sitzung |
| `18 02 FF 00` | `58 <n> [DTC hi, DTC lo, Status]…` | Fehlerspeicher |
| `14 FF 00` | `54 FF 00` | Fehlerspeicher löschen (nach `10 92`) |
| `17 <hi> <lo>` | `57 01 <hi> <lo> <Status> <Umgebungsdaten>` | Umgebungsdaten zu einem Fehler |
| `21 01` | 4 × 4 Byte | eingelernte Sensor-IDs (Einlernliste, nicht Radreihenfolge) |
| `1A 87` | DCX-Identifikation | Lieferant, HW/SW-Stand, Teilenummer |

Der OVMS-Befehl `obdii can1 request device` ordnet die Antworten auf `3E 01` und `17 …` nicht zu
(er erwartet ein Echo des zweiten Anfragebytes). Die Daten kommen trotzdem auf dem Bus an und
lassen sich per Mitschnitt lesen.

Umgebungsdaten (Daimler-Standard, 16 km je Schritt): `[b0][km erstes Auftreten /16, 2 Byte]
[km letztes Auftreten /16, 2 Byte][Häufigkeit][Fahrzyklen seit letztem Auftreten, 255 = gesättigt]`
und beim RDKS zusätzlich 4 Byte Sensor-ID bei sensorbezogenen Fehlern.

### Fehlercodes

Anzeige als SAE-Code und in der Daimler-Hex-Schreibweise (wie in DAS/Xentry).

| SAE | Daimler | Bedeutung |
|---|---|---|
| U1162 | D162 | Reifendrucksensor 1 (vorne links): Funkverbindung gestört (abgeleitet) |
| U1163 | D163 | Reifendrucksensor 2 (vorne rechts): Funkverbindung gestört (abgeleitet) |
| U1164 | D164 | Reifendrucksensor 3 (hinten links): Funkverbindung gestört |
| U1165 | D165 | Reifendrucksensor 4 (hinten rechts): Funkverbindung gestört |
| B2279 | A279 | RDKS-Fehler ohne Sensorbezug, Bedeutung nicht öffentlich dokumentiert |
| U1131 | D131 | Bedeutung nicht öffentlich dokumentiert |

Statusbyte nach ISO 14230-3: Bits 6..5 = 01 bedeutet "gespeichert, aktuell nicht vorhanden",
11 "aktuell vorhanden"; Bit 7 = Warnlampe angefordert.

## Einordnung des sporadischen Fehlers

Beim untersuchten Fahrzeug setzten die beiden hinteren Sensoren sporadisch aus (Fehlercodes
D164/D165 bis zu 19-mal seit etwa 79 300 km). Die Sensoren leben, liegen aber mit ihrem Signal
an der Empfangsgrenze des vorn sitzenden Steuergeräts. Wahrscheinlichste Ursache sind die
nachlassenden Batterien der rund 12 Jahre alten Sensoren. Kommen die Fehler nach dem Löschen
wieder, ist ein Sensortausch fällig.
