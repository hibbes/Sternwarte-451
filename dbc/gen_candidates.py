#!/usr/bin/env python3
# smart451_candidates.dbc - UNBESTAETIGTE Kandidaten.
# Nach Abgleich mit dem echten Fahr-Dump (12.08.2026, 6,35 Mio Frames): 10 der 12
# B250e/Benziner-Kandidaten kommen am 451 ED3 GAR NICHT vor und wurden entfernt
# (105,19F,203,205,20B,23A,33D,34E,34F,3EB). 0x212 wurde als Speed+PowerFlow
# entschluesselt und ist nach smart451.dbc gewandert. Einzig 0x0C2 (Lenkung) ist
# im Dump real vorhanden (124k Frames), aber noch nicht dekodiert.
def be(b): return b*8+7
MSGS=[
 (0x0C2,"cand_Steering",8,[
    ("cand_steer_a", be(2),8,1,0,0,255,"","Lenkwinkel A (im Dump vorhanden 124k Frames, noch zu dekodieren)"),
    ("cand_steer_b", be(3),8,1,0,0,255,"","B"),
    ("cand_steer_c", be(4),8,1,0,0,255,"","C")]),
]
out=['VERSION "smart451 KANDIDATEN (nach Dump-Abgleich 12.08.2026: nur noch 0x0C2 Lenkung offen)"','','NS_ :','','BS_:','','BU_ Vehicle Tester','']
cm=[]
for mid,name,dlc,sigs in MSGS:
    out.append("BO_ %d %s: %d Vehicle"%(mid,name,dlc))
    for nm,sb,ln,fac,off,mn,mx,unit,k in sigs:
        out.append(' SG_ %s : %d|%d@0+ (%s,%s) [%s|%s] "%s" Tester'%(nm,sb,ln,fac,off,mn,mx,unit))
        if k: cm.append('CM_ SG_ %d %s "%s";'%(mid,nm,k))
    out.append("")
open("smart451_candidates.dbc","w").write("\n".join(out+cm)+"\n")
print("candidates:",len(MSGS),"Botschaften")
