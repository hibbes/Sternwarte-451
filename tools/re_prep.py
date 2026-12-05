#!/usr/bin/env python3
"""re_prep.py - Reverse-Engineering-Datenaufbereitung aus einem CRTD-Dump.

Ein Durchlauf ueber den Dump:
 - dekodiert bekannte Referenzsignale aus smart451.dbc (carry-forward)
 - erkennt Fahrsegmente (Speed > 0.5 km/h, Stopp > 20 s trennt)
 - je Ziel-ID: Byte-Statistik (ganze Aufnahme) + ausgerichtete CSV (nur Fahrt, ~5 Hz)

Aufruf: python3 re_prep.py <smart451.dbc> <dump.crtd> <outdir>
Bekannte Referenzsignale und Ziel-IDs unten anpassbar.
"""
import re, sys, os
from collections import defaultdict

def parse_dbc(path):
    msgs = {}; cur = None
    for ln in open(path):
        m = re.match(r'^BO_ (\d+) (\S+):', ln)
        if m:
            cur = int(m.group(1)); msgs[cur] = {'name': m.group(2), 'sig': []}; continue
        m = re.match(r'^\s*SG_ (\S+)\s*:\s*(\d+)\|(\d+)@(\d)([+-])\s*\(([^,]+),([^)]+)\)', ln)
        if m and cur is not None:
            msgs[cur]['sig'].append(dict(name=m.group(1), sb=int(m.group(2)), ln=int(m.group(3)),
                order=int(m.group(4)), sign=m.group(5), fac=float(m.group(6)), off=float(m.group(7))))
    return msgs

def motorola(data, sb, length):
    byte = sb // 8; bit = sb % 8; val = 0
    for _ in range(length):
        if byte >= len(data): return None
        val = (val << 1) | ((data[byte] >> bit) & 1)
        if bit > 0: bit -= 1
        else: bit = 7; byte += 1
    return val

def decode(data, s):
    raw = motorola(data, s['sb'], s['ln'])
    if raw is None: return None
    if s['sign'] == '-' and raw >= (1 << (s['ln'] - 1)): raw -= (1 << s['ln'])
    return raw * s['fac'] + s['off']

DBC, DUMP, OUT = sys.argv[1], sys.argv[2], sys.argv[3]
os.makedirs(OUT, exist_ok=True)
dbc = parse_dbc(DBC)

REF = ['Speed', 'Handbrake', 'RealSOC', 'Throttle', 'Range_est', 'HV_current', 'HV_voltage', 'Gear_raw', 'Powerflow']
refset = set(REF)
ref_msgs = defaultdict(list)
for mid, mm in dbc.items():
    for s in mm['sig']:
        if s['name'] in refset: ref_msgs[mid].append((s['name'], s))

TARGETS = [0x212, 0x210, 0x218, 0x230, 0x308, 0x672, 0x300, 0x328, 0x338, 0x270, 0x208, 0x358,
           0x168, 0x0E0, 0x1E1, 0x149, 0x151, 0x156, 0x119, 0x236, 0x608, 0x2F1, 0x305, 0x101, 0x510, 0x111]
tset = set(TARGETS)

line_re = re.compile(r'^\s*(\d+(?:\.\d+)?)\s+\d*[RT](?:11|29)\s+([0-9a-fA-F]+)\s+((?:[0-9a-fA-F]{1,2}\s*)+)')

cur = {n: None for n in REF}
bstats = {t: [dict(mn=256, mx=-1, vals=set(), n=0, changes=0, prev=None) for _ in range(8)] for t in TARGETS}
writers = {}; rowcount = defaultdict(int)
DS = 1.0 / 5.0
last_emit = {t: -1e9 for t in TARGETS}
driving = False; seg_start = None; seg_max = 0.0; segments = []; last_move_ts = None

for ln in open(DUMP):
    m = line_re.match(ln)
    if not m: continue
    ts = float(m.group(1)); cid = int(m.group(2), 16)
    data = [int(x, 16) for x in m.group(3).split()]
    rm = ref_msgs.get(cid)
    if rm:
        for name, s in rm:
            v = decode(data, s)
            if v is None: continue
            if name == 'Speed' and v > 250: continue  # 0x3FFF-Sentinel (=910 km/h) ungueltig, alten Wert halten
            cur[name] = v
        spd = cur['Speed']
        if spd is not None:
            if spd > 0.5:
                if not driving: driving = True; seg_start = ts; seg_max = spd
                else: seg_max = max(seg_max, spd)
                last_move_ts = ts
            elif driving and last_move_ts is not None and ts - last_move_ts > 20:
                segments.append((seg_start, last_move_ts, seg_max)); driving = False
    if cid in tset:
        bs = bstats[cid]
        for i in range(min(8, len(data))):
            b = data[i]; st = bs[i]; st['n'] += 1
            if b < st['mn']: st['mn'] = b
            if b > st['mx']: st['mx'] = b
            if len(st['vals']) <= 64: st['vals'].add(b)
            if st['prev'] is not None and b != st['prev']: st['changes'] += 1
            st['prev'] = b
        if driving and ts - last_emit[cid] >= DS:
            last_emit[cid] = ts
            w = writers.get(cid)
            if w is None:
                w = open(os.path.join(OUT, f'id_{cid:03X}.csv'), 'w')
                w.write('ts,' + ','.join(f'b{i}' for i in range(8)) + ',' + ','.join(REF) + '\n')
                writers[cid] = w
            bb = [str(data[i]) if i < len(data) else '' for i in range(8)]
            rr = ['' if cur[n] is None else f'{cur[n]:.3f}' for n in REF]
            w.write(f'{ts:.3f},' + ','.join(bb) + ',' + ','.join(rr) + '\n')
            rowcount[cid] += 1

if driving and last_move_ts is not None: segments.append((seg_start, last_move_ts, seg_max))
for w in writers.values(): w.close()

merged = []
for s in segments:
    if merged and s[0] - merged[-1][1] < 30: merged[-1] = (merged[-1][0], s[1], max(merged[-1][2], s[2]))
    else: merged.append(list(s))
with open(os.path.join(OUT, 'drive_segments.txt'), 'w') as f:
    f.write(f"# {len(merged)} Fahrsegmente (Stopp > 20s trennt, < 30s wieder verschmolzen)\n")
    for a, b, mx in merged:
        f.write(f"{a:.1f} - {b:.1f}  Dauer {b-a:.0f}s  vmax {mx:.0f} km/h\n")

with open(os.path.join(OUT, 'byte_stats.txt'), 'w') as f:
    f.write("Byte-Statistik je Ziel-ID ueber die GANZE Aufnahme (0..7 = Byte-Position)\n")
    for t in TARGETS:
        bs = bstats[t]; nn = bs[0]['n']
        f.write(f"\n0x{t:03X}  ({nn} Frames)\n")
        for i in range(8):
            st = bs[i]
            if st['n'] == 0: continue
            nd = len(st['vals']); chr_ = st['changes'] / max(1, st['n'])
            kind = 'const' if nd == 1 else ('enum/flags' if nd <= 8 else ('schnell' if chr_ > 0.5 else 'variabel'))
            vals = sorted(st['vals']) if nd <= 16 else f'{nd}+ versch.'
            f.write(f"  b{i}: min={st['mn']:3d} max={st['mx']:3d} distinct={nd:3} change={chr_:.2f} {kind:10} vals={vals}\n")

print(f"Fahrsegmente: {len(merged)}  Gesamtfahrzeit {sum(b-a for a,b,_ in merged):.0f}s")
print("Ziel-CSVs (Zeilen): " + ', '.join(f'{c:03X}={rowcount[c]}' for c in sorted(rowcount)))
print(f"-> {OUT}/  (id_XXX.csv, drive_segments.txt, byte_stats.txt)")
