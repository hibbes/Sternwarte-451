#!/usr/bin/env python3
"""dbc_decode.py - wendet eine DBC auf eine CAN-Momentaufnahme an.
Eingabe: eine DBC und eine RE-list-Datei (OVMS 're list') ODER eine CRTD-Datei.
Gibt je Botschaft die dekodierten, benannten Signalwerte aus.
  python3 dbc_decode.py smart451.dbc snapshot.txt
"""
import re, sys

def parse_dbc(path):
    msgs={}
    cur=None
    for ln in open(path):
        m=re.match(r'^BO_ (\d+) (\S+):', ln)
        if m: cur=int(m.group(1)); msgs[cur]={'name':m.group(2),'sig':[]}; continue
        m=re.match(r'^\s*SG_ (\S+)\s*:\s*(\d+)\|(\d+)@(\d)([+-])\s*\(([^,]+),([^)]+)\)\s*\[[^\]]*\]\s*"([^"]*)"', ln)
        if m and cur is not None:
            msgs[cur]['sig'].append(dict(name=m.group(1),sb=int(m.group(2)),ln=int(m.group(3)),
                order=int(m.group(4)),sign=m.group(5),fac=float(m.group(6)),off=float(m.group(7)),unit=m.group(8)))
    return msgs

def motorola(data, sb, length):
    # sb = globaler MSB-Bit (byte*8+bit, bit 0=LSB..7=MSB); Motorola-Sawtooth abwaerts
    byte=sb//8; bit=sb%8; val=0
    for _ in range(length):
        if byte>=len(data): return None
        val=(val<<1)|((data[byte]>>bit)&1)
        if bit>0: bit-=1
        else: bit=7; byte+=1
    return val

def decode(data, sig):
    raw=motorola(data, sig['sb'], sig['ln'])
    if raw is None: return None,None
    if sig['sign']=='-' and raw>=(1<<(sig['ln']-1)): raw-=(1<<sig['ln'])
    return raw, raw*sig['fac']+sig['off']

def parse_relist(path):
    frames={}
    for ln in open(path):
        m=re.match(r'^\s*can\d*/([0-9a-fA-F]+)\s+\d+\s+\d+\s+((?:[0-9a-fA-F]{2} )+)', ln)
        if m:
            frames[int(m.group(1),16)]=[int(x,16) for x in m.group(2).split()]
    return frames

def parse_crtd(path):
    # letzter Frame je ID
    frames={}
    for ln in open(path):
        m=re.match(r'^\s*\d+(?:\.\d+)?\s+\d*[RT](?:11|29)\s+([0-9a-fA-F]+)\s+((?:[0-9a-fA-F]{1,2}\s*)+)', ln)
        if m: frames[int(m.group(1),16)]=[int(x,16) for x in m.group(2).split()]
    return frames

dbc=parse_dbc(sys.argv[1])
src=sys.argv[2]
frames = parse_crtd(src) if src.endswith('.crtd') else parse_relist(src)
print("DBC: %d Botschaften, Quelle: %d CAN-IDs\n" % (len(dbc), len(frames)))
hit=0
for mid in sorted(dbc):
    if mid not in frames: continue
    hit+=1
    data=frames[mid]
    print("0x%03X %-18s  %s" % (mid, dbc[mid]['name'], ' '.join('%02x'%b for b in data)))
    for s in dbc[mid]['sig']:
        raw,phys=decode(data,s)
        if raw is None: continue
        inval = (s['ln']==8 and raw>=0xFE) or (s['ln']==16 and raw>=0xFFFE)
        flag=" (ungueltig 0xFF)" if inval else ""
        v="%.2f"%phys if phys!=int(phys) else "%d"%phys
        print("     %-16s = %s %s%s" % (s['name'], v, s['unit'], flag))
    print()
print("%d von %d DBC-Botschaften in der Aufnahme gefunden." % (hit, len(dbc)))
