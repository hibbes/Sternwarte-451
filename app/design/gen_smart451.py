#!/usr/bin/env python3
"""smart fortwo 451 in der Seitenansicht (Front rechts) fuer die Sternwarte-App.

Nachgezeichnet am 05.12.2026 nach Mareks eigenem Foto seines Autos (Profil, Verdeck zu),
gespiegelt. Die Punkte unten sind am Foto abgelesen (Raster in Zielkoordinaten), die
Kurven laufen per Catmull-Rom glatt durch sie hindurch. Massstab: Radstand 196 Einheiten,
Raeder bei x 177 und 373 auf y 331,2, Strasse ab y 360.

Aufruf:
  python3 gen_smart451.py app/design          drei Farbfassungen (gehen ins Repo)
  python3 gen_smart451.py app/design --ts     dazu die Werte fuer app/src/lib/smart451.ts

Liegt app/design/foto-eigenes-auto.jpg (640 x 480, Front links) daneben, entsteht zusaetzlich
smart451-ueberlagert.svg zur Kontrolle. Foto und Ueberlagerung bleiben lokal (.gitignore):
Im Foto stehen Hausnummer und GPS-Daten.
Stoffverdeck in allen drei Fassungen dunkelgrau wie in der App (vehicle.ts, ROOF.cabrio),
damit die Vorschau in den Einstellungen fuer dasselbe Auto genau die Fassung zeigt.
"""
import os
import sys


def num(v):
    return ('%.1f' % v).rstrip('0').rstrip('.')


def curve(pts):
    """Kubische Bezier-Stuecke (ohne M) per Catmull-Rom durch alle Punkte."""
    out = []
    for i in range(len(pts) - 1):
        p0 = pts[i - 1] if i > 0 else pts[i]
        p1, p2 = pts[i], pts[i + 1]
        p3 = pts[i + 2] if i + 2 < len(pts) else p2
        c1 = (p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6)
        c2 = (p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6)
        out.append('C %s %s %s %s %s %s' % tuple(num(v) for v in (*c1, *c2, *p2)))
    return ' '.join(out)


def move(p):
    return 'M %s %s' % (num(p[0]), num(p[1]))


def line(p):
    return 'L %s %s' % (num(p[0]), num(p[1]))


def smooth(pts):
    return move(pts[0]) + ' ' + curve(pts)


# Karosserie: hinten unten, Heck hoch, Dach, Frontscheibe, Haube, Front, dann die Radlaeufe
# (Kreise um die Radmitten, Radius 33,5) und die Schwelle auf y 340.
OUTLINE = [(143, 334), (142, 322), (141.8, 308), (145.5, 291), (150.5, 277), (154.5, 256), (157, 238),
           (160.3, 221), (164.8, 208.5), (175, 204.5), (194, 202), (226.5, 199.8), (265, 199.2),
           (281.5, 201.6), (296, 209.5), (310.5, 219.5), (336, 237), (355.5, 250), (363, 254.8),
           (381.3, 261), (394.5, 266), (404, 274), (410.3, 288.7), (412.9, 317.7), (411.5, 334)]
BODY = (smooth(OUTLINE) + ' L 410 337 L 405.3 340 A 33.5 33.5 0 1 0 340.7 340 L 208.8 340'
        ' A 33.5 33.5 0 1 0 145.2 340 Z')
# Radhaeuser: dunkel hinter den Raedern, bis zur Schwelle.
WELLS = 'M 145.2 340 A 33.5 33.5 0 1 1 208.8 340 Z M 340.7 340 A 33.5 33.5 0 1 1 405.3 340 Z'
# Oberkante des Stoffverdecks hinten (Strich in der Dachfarbe).
ROOF_EDGE = smooth([(162.5, 210.5), (170, 206.2), (181, 203.8), (195, 202.6)])
# Dachrahmen und A-Saeule des Tridion (Strich).
RAIL = smooth([(192, 203.9), (226.5, 202.9), (265, 202.4), (281, 204.6), (296, 211.5), (310, 221),
               (335, 238.2), (351, 249.2)])
# Tridion: Bogen hinter der Tuer, aussen (hinten) hinunter bis in die Schwellerleiste, innen
# (vorn) wieder hinauf.
C_OUT = [(194.3, 203.3), (185.7, 212.3), (179.7, 224.3), (175.7, 239), (175, 252.3), (179, 264.3),
         (191, 275), (200.3, 288.3), (209.7, 301.7), (219, 309.5), (228, 315.5), (235, 321), (241, 325),
         (250, 327.5), (262, 328.7), (280, 329.5), (300, 330), (318, 330.4), (323.2, 330), (324.8, 328.4)]
C_IN = [(323.6, 327.2), (320, 326.5), (300, 324.5), (280, 322.5), (260, 320.5), (250, 318.5), (240, 314.5),
        (231, 302), (218.3, 288.3), (209.7, 275), (203, 259), (202.3, 248.3), (203.7, 228.3), (207, 215),
        (210.5, 209.5), (213, 206)]
PILLAR = smooth(C_OUT) + ' ' + line(C_IN[0]) + ' ' + curve(C_IN) + ' Z'
# Seitenscheibe: Oberkante und A-Saeule, Bruestung, Hinterkante am Tridion.
WIN_TOP = [(209, 210), (240, 206.6), (270, 207), (283, 209.5), (299, 218), (320, 232), (336, 244.5),
           (341, 250.5)]
WIN_BACK = [(203, 250.8), (202.5, 232), (206, 215), (209, 210)]
WINDOW = smooth(WIN_TOP) + ' ' + line(WIN_BACK[0]) + ' ' + curve(WIN_BACK) + ' Z'
# Stoffverdeck hinten: Oberkante, am Tridion hinunter bis zur Bruestung, am Heck hinauf.
TOP = [(164.8, 208.5), (175, 204.8), (194, 202.4)]
TOP_FRONT = [(196, 202.8), (187.2, 212.5), (181.2, 224.5), (177.2, 239), (176.5, 251)]
TOP_BACK = [(155, 251), (157, 238), (160.3, 221), (164.8, 208.5)]
REARWIN = (smooth(TOP) + ' ' + line(TOP_FRONT[0]) + ' ' + curve(TOP_FRONT) + ' ' + line(TOP_BACK[0])
           + ' ' + curve(TOP_BACK) + ' Z')
# Spiegeldreieck vorn in der Scheibe.
CORNER = 'M 318 233 C 326 238 334 244.5 341 250.5 L 322 251 C 319 246 317.5 239 318 233 Z'
SEAL = 'M 203 251 L 341 251.5'
STRUT = 'M 230.5 208.5 L 229.8 250.5'
DOOR = smooth([(339.5, 253), (338.5, 280), (337.5, 305), (337.8, 331)])
HEAD = (394.2, 273.2)
HEAD_SHAPE = (10, 4, 28)
MIRROR = (325, 243.5)
TAILS = ((155.6, 259.7), (155.6, 274.2))
WHEELS = (177, 373)
WHEEL_Y = 331.2
VIEWBOX = '128 184 298 184'
ROAD_Y = 360

# Foto (Front links, 640 x 480) auf die Zielkoordinaten: gespiegelt, Radmitten im Foto bei
# x 396 und 192,7 (gespiegelt 244 und 447,3) auf y 253,8.
PHOTO = 'foto-eigenes-auto.jpg'
SCALE = 196 / 203.3


def svg(panel, tri, roof, glass, photo=False):
    def wheel(cx):
        return (f'<g transform="translate({cx} {WHEEL_Y})"><circle r="29.5" fill="#1d1d1f"/>'
                '<circle r="21.6" fill="#c9ced6"/><g fill="#1d1d1f"><circle cx="0" cy="-11" r="3.4"/>'
                '<circle cx="10.5" cy="-3.4" r="3.4"/><circle cx="6.5" cy="8.9" r="3.4"/>'
                '<circle cx="-6.5" cy="8.9" r="3.4"/><circle cx="-10.5" cy="-3.4" r="3.4"/>'
                '<circle r="2.6"/></g></g>')
    under = ''
    if photo:
        tx, ty = 177 + 396 * SCALE, WHEEL_Y - 253.8 * SCALE
        under = (f'<image href="{PHOTO}" width="640" height="480" '
                 f'transform="translate({tx:.2f} {ty:.2f}) scale({-SCALE:.5f} {SCALE:.5f})"/>')
    op = ' opacity="0.6"' if photo else ''
    hx, hy = HEAD
    rx, ry, rot = HEAD_SHAPE
    tails = ''.join(f'<ellipse cx="{num(x)}" cy="{num(y)}" rx="4.6" ry="5.2" fill="#c0392b"/>' for x, y in TAILS)
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="{VIEWBOX}">{under}<g{op}>
<defs><clipPath id="b"><path d="{BODY}"/></clipPath></defs>
<rect x="128" y="{ROAD_Y}" width="298" height="6" rx="3" fill="#9aa6ba"/>
<path d="{BODY}" fill="{panel}"/>
<path d="{WELLS}" fill="#1d1d1f"/>
<path d="{REARWIN}" fill="{roof}"/>
<g clip-path="url(#b)">
 <path d="{ROOF_EDGE}" fill="none" stroke="{roof}" stroke-width="4"/>
 <path d="{RAIL}" fill="none" stroke="{tri}" stroke-width="6.5"/>
 <path d="{PILLAR}" fill="{tri}"/>
</g>
<path d="{WINDOW}" fill="{glass}"/>
<path d="{CORNER}" fill="#1d1d1f"/>
<path d="{SEAL}" stroke="#1d1d1f" stroke-width="1.4" stroke-linecap="round"/>
<path d="{STRUT}" stroke="#1d1d1f" stroke-width="2.2" stroke-linecap="round"/>
<path d="{DOOR}" fill="none" stroke="#1d1d1f" stroke-width="1.2" stroke-linecap="round" opacity="0.7"/>
<ellipse cx="{num(MIRROR[0])}" cy="{num(MIRROR[1])}" rx="6.5" ry="5.6" fill="{tri}"/>
<ellipse cx="{num(hx)}" cy="{num(hy)}" rx="{rx}" ry="{ry}" transform="rotate({rot} {num(hx)} {num(hy)})" fill="#d9dde3"/>
{tails}
{wheel(WHEELS[0])}{wheel(WHEELS[1])}
</g></svg>
'''


def ts_values():
    """Die Werte fuer app/src/lib/smart451.ts (zum Einfuegen)."""
    names = ['BODY', 'WELLS', 'ROOF_EDGE', 'RAIL', 'PILLAR', 'WINDOW', 'REARWIN', 'CORNER', 'SEAL', 'STRUT', 'DOOR']
    out = [f"  {n}: '{globals()[n]}'," for n in names]
    out.append(f'  HEAD: [{num(HEAD[0])}, {num(HEAD[1])}] as [number, number],')
    out.append(f'  HEAD_SHAPE: [{HEAD_SHAPE[0]}, {HEAD_SHAPE[1]}, {HEAD_SHAPE[2]}] as [number, number, number],')
    out.append(f'  MIRROR: [{num(MIRROR[0])}, {num(MIRROR[1])}] as [number, number],')
    out.append('  TAILS: [' + ', '.join(f'[{num(x)}, {num(y)}]' for x, y in TAILS) + '] as [number, number][],')
    return '\n'.join(out)


if __name__ == '__main__':
    d = sys.argv[1]
    if os.path.exists(os.path.join(d, PHOTO)):
        open(d+'/smart451-ueberlagert.svg','w').write(svg('#f4f5f7','#b9bec5','#1d1d1f','#e6eef4',True))
    open(d+'/smart451-marek.svg','w').write(svg('#16171a','#b9bec5','#2e2f33','#bfe3f2'))
    open(d+'/smart451-rot.svg','w').write(svg('#c8102e','#2b2b2e','#2e2f33','#bfe3f2'))
    open(d+'/smart451-weiss.svg','w').write(svg('#f4f5f7','#b9bec5','#2e2f33','#bfe3f2'))
    if '--ts' in sys.argv:
        print(ts_values())
