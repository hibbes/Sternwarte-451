#!/usr/bin/env python3
"""can-diff.py - findet die RDKS-Botschaft im CAN-Mitschnitt.

Vergleicht zwei CRTD-Mitschnitte (OVMS) und sucht Botschaften, deren Inhalt
sich zwischen beiden geändert hat. Anwendung: einmal mit normalem Reifendruck
aufzeichnen, dann an einem Rad Luft ablassen und nochmal aufzeichnen. Was sich
ändert, ist der Kandidat.

    python3 can-diff.py vorher.crtd nachher.crtd

Ein einzelner Mitschnitt lässt sich auch an einem Zeitpunkt aufteilen:

    python3 can-diff.py fahrt.crtd --trennen 14:32:10

Die Kunst ist das Aussortieren: Zähler, Prüfsummen und Sensorrauschen ändern
sich dauernd und sind uninteressant. Gesucht ist ein Byte, das **innerhalb**
jeder Aufnahme stabil bleibt und **zwischen** den Aufnahmen einen anderen Wert
hat.
"""

import argparse
import re
import sys
from collections import defaultdict
from datetime import datetime

# 1542473901.020305 1R11 213 00 00 00 00 c0 01 00 00
ZEILE = re.compile(r"^\s*(\d+(?:\.\d+)?)\s+(\d*)([RT])(11|29)\s+([0-9a-fA-F]+)\s*(.*)$")

# Ab wie vielen verschiedenen Werten gilt ein Byte als "wechselt dauernd"
STABIL_GRENZE = 3


class Botschaft:
    __slots__ = ("bus", "kennung", "anzahl", "erst", "letzt", "werte", "laengen")

    def __init__(self, bus, kennung):
        self.bus = bus
        self.kennung = kennung
        self.anzahl = 0
        self.erst = None
        self.letzt = None
        self.werte = defaultdict(set)      # Byteposition -> Menge der Werte
        self.laengen = set()

    def dazu(self, zeit, daten):
        self.anzahl += 1
        if self.erst is None:
            self.erst = zeit
        self.letzt = zeit
        self.laengen.add(len(daten))
        for i, b in enumerate(daten):
            if len(self.werte[i]) <= 64:   # Deckel gegen Speicherfrass
                self.werte[i].add(b)

    def stabil(self, pos):
        return 0 < len(self.werte.get(pos, ())) <= STABIL_GRENZE


def lesen(pfad, von=None, bis=None):
    """Liest eine CRTD-Datei. von/bis sind Zeitstempel in Sekunden."""
    botschaften = {}
    zeiten = []
    fehlerhaft = 0
    with open(pfad, errors="replace") as fh:
        for zeile in fh:
            zeile = zeile.strip()
            if not zeile or zeile[0] not in "0123456789":
                continue                    # Kommentar-, Event- oder Statuszeile
            m = ZEILE.match(zeile)
            if not m:
                fehlerhaft += 1
                continue
            zeit = float(m.group(1))
            if von is not None and zeit < von:
                continue
            if bis is not None and zeit >= bis:
                continue
            bus = int(m.group(2)) if m.group(2) else 1
            kennung = int(m.group(5), 16)
            try:
                daten = [int(x, 16) for x in m.group(6).split()]
            except ValueError:
                fehlerhaft += 1
                continue
            schluessel = (bus, kennung)
            b = botschaften.get(schluessel)
            if b is None:
                b = Botschaft(bus, kennung)
                botschaften[schluessel] = b
            b.dazu(zeit, daten)
            zeiten.append(zeit)
    return botschaften, zeiten, fehlerhaft


def zeit_deuten(zeiten):
    """Unterscheidet Epochenzeit von Laufzeit seit dem Booten."""
    if not zeiten:
        return "keine Daten"
    t = zeiten[0]
    if t > 1_000_000_000:
        return (f"Epochenzeit, {datetime.fromtimestamp(zeiten[0]):%d.%m.%Y %H:%M:%S} "
                f"bis {datetime.fromtimestamp(zeiten[-1]):%H:%M:%S}")
    return (f"ACHTUNG Laufzeit seit Boot ({t:.1f} bis {zeiten[-1]:.1f} s), "
            f"das OVMS hatte keine Uhrzeit. Fuer die Zeitleiste unbrauchbar.")


def hexmenge(werte):
    if len(werte) > STABIL_GRENZE:
        return f"wechselt ({len(werte)} Werte)"
    return "{" + ", ".join(f"0x{v:02x}" for v in sorted(werte)) + "}"


def bewerten(a, b):
    """Vergleicht eine Botschaft aus beiden Aufnahmen, liefert (Punkte, Zeilen)."""
    punkte = 0
    zeilen = []
    positionen = sorted(set(a.werte) | set(b.werte))
    for pos in positionen:
        wa, wb = a.werte.get(pos, set()), b.werte.get(pos, set())
        if not wa or not wb:
            continue
        if wa == wb:
            continue
        disjunkt = not (wa & wb)
        stabil_a, stabil_b = a.stabil(pos), b.stabil(pos)
        if stabil_a and stabil_b and disjunkt:
            p = 100
            urteil = "STABIL und verschieden"
        elif disjunkt:
            p = 55
            urteil = "verschieden, aber unruhig"
        elif stabil_a != stabil_b:
            p = 30
            urteil = "Stabilitaet geaendert"
        else:
            p = 10
            urteil = "ueberlappend"
        punkte = max(punkte, p)
        richtung = ""
        if stabil_a and stabil_b:
            if max(wb) < min(wa):
                richtung = "  (Wert GESUNKEN, passt zu abgelassener Luft)"
            elif min(wb) > max(wa):
                richtung = "  (Wert gestiegen)"
        zeilen.append(f"      Byte {pos}: vorher {hexmenge(wa)}  nachher {hexmenge(wb)}"
                      f"   {urteil}{richtung}")
    return punkte, zeilen


def main():
    p = argparse.ArgumentParser(description="Findet geaenderte CAN-Botschaften in CRTD-Mitschnitten")
    p.add_argument("datei_a", help="Mitschnitt vorher")
    p.add_argument("datei_b", nargs="?", help="Mitschnitt nachher (entfaellt bei --trennen)")
    p.add_argument("--trennen", help="eine Datei an diesem Zeitpunkt teilen, "
                                     "als HH:MM:SS oder als Epochensekunde")
    p.add_argument("--mindestens", type=int, default=3,
                   help="Botschaften mit weniger Frames ignorieren (Standard 3)")
    p.add_argument("--alle", action="store_true", help="auch schwache Treffer zeigen")
    args = p.parse_args()

    if args.trennen:
        grenze = args.trennen
        if ":" in grenze:
            heute = datetime.now().date()
            h, m, s = (int(x) for x in grenze.split(":"))
            grenze = datetime.combine(heute, datetime.min.time()).replace(
                hour=h, minute=m, second=s).timestamp()
        else:
            grenze = float(grenze)
        a, za, fa = lesen(args.datei_a, bis=grenze)
        b, zb, fb = lesen(args.datei_a, von=grenze)
        namen = ("vor der Trennung", "nach der Trennung")
    else:
        if not args.datei_b:
            p.error("zweite Datei fehlt (oder --trennen benutzen)")
        a, za, fa = lesen(args.datei_a)
        b, zb, fb = lesen(args.datei_b)
        namen = (args.datei_a, args.datei_b)

    print(f"A: {namen[0]}")
    print(f"   {len(za)} Frames, {len(a)} verschiedene Botschaften, {zeit_deuten(za)}")
    print(f"B: {namen[1]}")
    print(f"   {len(zb)} Frames, {len(b)} verschiedene Botschaften, {zeit_deuten(zb)}")
    if fa or fb:
        print(f"   nicht lesbare Zeilen: {fa} und {fb}")
    print()

    nur_a = sorted(set(a) - set(b))
    nur_b = sorted(set(b) - set(a))
    if nur_b:
        print("BOTSCHAFTEN, DIE ES NUR NACHHER GIBT (heisse Spur bei Ereignismeldungen):")
        for s in nur_b:
            if b[s].anzahl >= args.mindestens:
                print(f"   Bus {s[0]}  ID 0x{s[1]:03X}   {b[s].anzahl} Frames")
        print()
    if nur_a:
        print("Botschaften, die es nur vorher gab:")
        for s in nur_a:
            if a[s].anzahl >= args.mindestens:
                print(f"   Bus {s[0]}  ID 0x{s[1]:03X}   {a[s].anzahl} Frames")
        print()

    treffer = []
    for s in sorted(set(a) & set(b)):
        if a[s].anzahl < args.mindestens or b[s].anzahl < args.mindestens:
            continue
        punkte, zeilen = bewerten(a[s], b[s])
        if zeilen:
            treffer.append((punkte, s, zeilen, a[s].anzahl, b[s].anzahl))
    treffer.sort(key=lambda t: (-t[0], t[1]))

    grenze = 0 if args.alle else 50
    gezeigt = [t for t in treffer if t[0] >= grenze]
    print(f"GEAENDERTE BOTSCHAFTEN: {len(treffer)} gefunden, "
          f"{len(gezeigt)} davon aussagekraeftig")
    print()
    for punkte, s, zeilen, na, nb in gezeigt[:25]:
        marke = "  <== bester Kandidat" if punkte >= 100 else ""
        print(f"   Bus {s[0]}  ID 0x{s[1]:03X}   Punkte {punkte}   "
              f"Frames {na} zu {nb}{marke}")
        for z in zeilen:
            print(z)
        print()
    if not gezeigt:
        print("   Nichts Belastbares. Moegliche Gruende: zu kurz aufgezeichnet, "
              "die Druckaenderung war zu klein, oder das RDKS-Steuergeraet haengt "
              "an einem LIN-Unterbus und ist am OBD-Stecker nicht sichtbar.")
        print("   Mit --alle auch die schwachen Treffer ansehen.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
