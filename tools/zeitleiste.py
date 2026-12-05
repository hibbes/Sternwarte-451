#!/usr/bin/env python3
"""zeitleiste.py - legt Funkmitschnitt und CAN-Mitschnitt nebeneinander.

Beantwortet die eine Frage, um die sich alles dreht: Wenn das Auto den
RDKS-Fehler setzt, hat unser Empfänger in dem Moment noch alle vier Sensoren
gehört? Wenn ja, liegt es am Steuergerät. Wenn nein, an Umgebung oder Sensoren.

    python3 zeitleiste.py --funk logs/tpms-....jsonl --can /sd/can.crtd

Optional eine CAN-Botschaft mitverfolgen, sobald wir sie kennen:

    ... --beobachte 0x3c1:3 --beobachte 0x3c1:4

Die beiden Geräte haben getrennte Uhren. Weicht das OVMS von der Laptopuhr ab,
mit --versatz korrigieren (Sekunden, die zur CAN-Zeit addiert werden).
"""

import argparse
import json
import re
import statistics
import sys
from collections import defaultdict
from datetime import datetime

# Die vier bekannten Sensoren des Fahrzeugs, ermittelt auf der Messfahrt 04.08.2026
EIGENE = ["05CB38E", "05CC791", "05CE89B", "05CD2A4"]

CRTD = re.compile(r"^\s*(\d+(?:\.\d+)?)\s+(\d*)([RT])(11|29)\s+([0-9a-fA-F]+)\s*(.*)$")


def funk_lesen(pfad):
    """Liest den JSONL-Mitschnitt von tpms-watch.py."""
    telegramme = []      # (zeit, kennung, rssi)
    stoerung = []        # (zeit, Pulszuege je Sekunde)
    ereignisse = []      # (zeit, Text)
    letzte_stats = None
    intervall = 20
    with open(pfad, errors="replace") as fh:
        for zeile in fh:
            zeile = zeile.strip()
            if not zeile.startswith("{"):
                continue
            try:
                r = json.loads(zeile)
            except json.JSONDecodeError:
                continue
            if "stats_intervall_s" in r:
                intervall = r["stats_intervall_s"]
                continue
            if r.get("zustand"):
                ereignisse.append((r["zeit"], f"Zustand: {r.get('label','?')}"))
                continue
            if r.get("marke"):
                ereignisse.append((r["zeit"], f"Marke: {r.get('rad','?')}"))
                continue
            t = zeit_aus(r)
            if t is None:
                continue
            if "frames" in r:
                abstand = (t - letzte_stats) if letzte_stats else intervall
                letzte_stats = t
                anzahl = int(r["frames"].get("count", 0) or 0)
                stoerung.append((t, anzahl / max(abstand, 0.5)))
            elif "model" in r:
                art = str(r.get("type", "")).upper() == "TPMS" or "pressure_kPa" in r
                if art:
                    telegramme.append((t, str(r.get("id", "?")), r.get("rssi")))
    return telegramme, stoerung, ereignisse


def zeit_aus(rec):
    s = rec.get("time")
    if not s:
        return None
    for form in ("%Y-%m-%dT%H:%M:%S.%f", "%Y-%m-%dT%H:%M:%S",
                 "%Y-%m-%d %H:%M:%S.%f", "%Y-%m-%d %H:%M:%S"):
        try:
            return datetime.strptime(s, form).timestamp()
        except ValueError:
            continue
    return None


def can_lesen(pfad, versatz, beobachtet):
    """Liest CRTD. beobachtet ist eine Liste von (canid, byteposition)."""
    rahmen = []          # (zeit, kennung)
    werte = defaultdict(list)   # (kennung, pos) -> [(zeit, wert)]
    zeiten = []
    with open(pfad, errors="replace") as fh:
        for zeile in fh:
            zeile = zeile.strip()
            if not zeile or zeile[0] not in "0123456789":
                continue
            m = CRTD.match(zeile)
            if not m:
                continue
            t = float(m.group(1)) + versatz
            kennung = int(m.group(5), 16)
            zeiten.append(t)
            rahmen.append((t, kennung))
            if beobachtet:
                daten = None
                for kid, pos in beobachtet:
                    if kid != kennung:
                        continue
                    if daten is None:
                        try:
                            daten = [int(x, 16) for x in m.group(6).split()]
                        except ValueError:
                            break
                    if pos < len(daten):
                        werte[(kennung, pos)].append((t, daten[pos]))
    return rahmen, werte, zeiten


def eimer(t, takt, start):
    return int((t - start) // takt)


def main():
    p = argparse.ArgumentParser(description="Gemeinsame Zeitleiste aus Funk und CAN")
    p.add_argument("--funk", required=True, help="JSONL von tpms-watch.py")
    p.add_argument("--can", help="CRTD-Mitschnitt vom OVMS")
    p.add_argument("--versatz", type=float, default=0.0,
                   help="Sekunden, die zur CAN-Zeit addiert werden (Uhrenabgleich)")
    p.add_argument("--takt", type=int, default=60, help="Zeilenbreite in Sekunden")
    p.add_argument("--sensoren", default=",".join(EIGENE),
                   help="eigene Sensor-IDs, kommagetrennt")
    p.add_argument("--beobachte", action="append", default=[],
                   help="CAN-Byte mitschreiben, Form 0x3c1:3")
    args = p.parse_args()

    eigene = [s.strip().upper() for s in args.sensoren.split(",") if s.strip()]
    beobachtet = []
    for b in args.beobachte:
        try:
            kid, pos = b.split(":")
            beobachtet.append((int(kid, 16), int(pos)))
        except ValueError:
            p.error(f"--beobachte erwartet die Form 0x3c1:3, nicht {b!r}")

    telegramme, stoerung, ereignisse = funk_lesen(args.funk)
    if not telegramme and not stoerung:
        print("Der Funkmitschnitt enthaelt weder Telegramme noch Statistik.")
        return 1

    rahmen, werte, can_zeiten = ([], {}, [])
    if args.can:
        rahmen, werte, can_zeiten = can_lesen(args.can, args.versatz, beobachtet)
        if can_zeiten and can_zeiten[0] - args.versatz < 1_000_000_000:
            print("ACHTUNG: Die CAN-Zeitstempel sind Laufzeit seit dem Booten, keine")
            print("Uhrzeit. Das OVMS war ohne Zeitsynchronisation. Ohne --versatz")
            print("passen die beiden Mitschnitte nicht zusammen.")
            print()

    alle = [t for t, _, _ in telegramme] + [t for t, _ in stoerung] + \
           [t for t, _ in rahmen] + [t for t, _ in ereignisse]
    start, ende = min(alle), max(alle)

    tel_pro = defaultdict(lambda: defaultdict(int))
    fremd_pro = defaultdict(int)
    for t, kennung, _ in telegramme:
        k = eimer(t, args.takt, start)
        if kennung.upper() in eigene:
            tel_pro[k][kennung.upper()] += 1
        else:
            fremd_pro[k] += 1
    stoer_pro = defaultdict(list)
    for t, rate in stoerung:
        stoer_pro[eimer(t, args.takt, start)].append(rate)
    can_pro = defaultdict(int)
    for t, _ in rahmen:
        can_pro[eimer(t, args.takt, start)] += 1
    wert_pro = defaultdict(dict)
    for (kid, pos), folge in werte.items():
        for t, v in folge:
            wert_pro[eimer(t, args.takt, start)][(kid, pos)] = v
    ereignis_pro = defaultdict(list)
    for t, text in ereignisse:
        ereignis_pro[eimer(t, args.takt, start)].append(text)

    kurz = [s[-4:] for s in eigene]
    kopf = f"{'Uhrzeit':>8} {'Sensoren':^{max(9,len(eigene)*2-1)}} {'Tel':>4} {'fremd':>5} {'Stoer/s':>8}"
    if args.can:
        kopf += f" {'CAN/s':>6}"
    for kid, pos in beobachtet:
        kopf += f" {f'{kid:03X}[{pos}]':>9}"
    print(f"Zeitraum {datetime.fromtimestamp(start):%d.%m. %H:%M:%S} bis "
          f"{datetime.fromtimestamp(ende):%H:%M:%S}, Raster {args.takt} s")
    print(f"Eigene Sensoren in dieser Reihenfolge: {'  '.join(kurz)}")
    print()
    print(kopf)
    print("-" * len(kopf))

    luecken = []
    for k in range(eimer(ende, args.takt, start) + 1):
        zeit = datetime.fromtimestamp(start + k * args.takt)
        anwesend = tel_pro.get(k, {})
        karte = "".join("*" if s in anwesend else "." for s in eigene)
        gesamt = sum(anwesend.values())
        st = stoer_pro.get(k)
        stext = f"{statistics.mean(st):.1f}" if st else "-"
        zeile = f"{zeit:%H:%M:%S} {karte:^{max(9,len(eigene)*2-1)}} {gesamt:>4} " \
                f"{fremd_pro.get(k,0):>5} {stext:>8}"
        if args.can:
            zeile += f" {can_pro.get(k,0)/args.takt:>6.0f}"
        for kid, pos in beobachtet:
            v = wert_pro.get(k, {}).get((kid, pos))
            zeile += f" {('0x%02x' % v) if v is not None else '-':>9}"
        print(zeile)
        for text in ereignis_pro.get(k, []):
            print(f"{'':>8}   >>> {text}")
        if gesamt and len(anwesend) < len(eigene):
            luecken.append((zeit, [s for s in eigene if s not in anwesend]))

    print()
    print("Zeichen: * gehoert, . in diesem Zeitraum nicht gehoert")
    print()
    if luecken:
        print(f"ZEITRAEUME MIT LUECKEN ({len(luecken)}), in denen mindestens ein eigener")
        print("Sensor sendete und mindestens einer fehlte:")
        for zeit, fehlend in luecken[:20]:
            print(f"   {zeit:%H:%M:%S}   nicht gehoert: {', '.join(fehlend)}")
        if len(luecken) > 20:
            print(f"   ... und {len(luecken)-20} weitere")
        print()
        print("Das sind die Zeitpunkte, die mit dem Fehlerspeicher oder der")
        print("Warnleuchte abzugleichen sind.")
    else:
        print("Keine Luecken: in jedem Zeitraum mit Empfang waren alle vier da,")
        print("oder es gab gar keinen Empfang.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
