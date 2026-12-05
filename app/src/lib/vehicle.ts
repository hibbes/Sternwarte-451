// Das eigene Auto (Einstellungen, Abschnitt "Dein smart"): Farben, in denen der smart in der
// Ladeanzeige und in der Vorschau fährt. Gespeichert in vehicle.json (Backend: config.rs),
// nie in conn.json.

/** Farben als "#rrggbb" (klein), `cabrio`: Stoffverdeck statt Glasdach. */
export interface Vehicle { tridion: string; body: string; cabrio: boolean; }
/** Eine Vorgabefarbe der Auswahl. */
export interface Paint { name: string; hex: string; }

/** Sicherheitszelle: ab Werk schwarz, silber oder weiß. */
export const TRIDION_PAINTS: Paint[] = [
  { name: 'Schwarz', hex: '#2b2b2e' },
  { name: 'Silber', hex: '#b9bec5' },
  { name: 'Weiß', hex: '#f4f5f7' },
];

/** Karosserieteile: die typischen Farben des 451. */
export const BODY_PAINTS: Paint[] = [
  { name: 'Schwarz', hex: '#16171a' },
  { name: 'Weiß', hex: '#f4f5f7' },
  { name: 'Silber', hex: '#c9cdd2' },
  { name: 'Rot', hex: '#c8102e' },
  { name: 'Blau', hex: '#1f4f9e' },
  { name: 'Gelb', hex: '#f2c400' },
  { name: 'Grün', hex: '#6cb33f' },
  { name: 'Orange', hex: '#ee6f1d' },
  { name: 'Grau matt', hex: '#63666b' },
];

/** Dach: Cabrio mit dunkelgrauem Stoffverdeck, Coupé mit dunkel getöntem Glasdach. */
export const ROOF = { cabrio: '#2e2f33', coupe: '#1b2733' };

/** Mareks Auto: Tridion silber, Karosserie schwarz, Cabrio. Dieselben Werte stehen im
 *  Backend (unlesbare Datei) und in theme.css (vehicle.test.mjs prüft das). */
export const DEFAULT_VEHICLE: Vehicle = { tridion: '#b9bec5', body: '#16171a', cabrio: true };

/** Genau "#rrggbb": Die Farbe geht als CSS-Wert in die Zeichnung, sonst nichts. */
export function isHexColor(s: unknown): s is string {
  return typeof s === 'string' && /^#[0-9a-f]{6}$/i.test(s);
}

/** Gespeichertes Auto, geprüft; alles Unbrauchbare ergibt die Voreinstellung. */
export function normalizeVehicle(x: unknown): Vehicle {
  const v = (x ?? {}) as Partial<Record<keyof Vehicle, unknown>>;
  if (!isHexColor(v.tridion) || !isHexColor(v.body) || typeof v.cabrio !== 'boolean') {
    return { ...DEFAULT_VEHICLE };
  }
  return { tridion: v.tridion.toLowerCase(), body: v.body.toLowerCase(), cabrio: v.cabrio };
}

/** Name der Vorgabefarbe, oder null für eine frei gewählte Farbe. */
export function paintName(paints: Paint[], hex: string): string | null {
  return paints.find(p => p.hex === hex.toLowerCase())?.name ?? null;
}

/** Die drei Farben, die vom eigenen Auto abhängen (CSS-Variablen der Zeichnung). */
export function carColors(v: Vehicle): { body: string; tridion: string; roof: string } {
  return { body: v.body, tridion: v.tridion, roof: v.cabrio ? ROOF.cabrio : ROOF.coupe };
}

/** Freier Farbwähler: "#rrggbb" nach Farbton (0 bis 360), Sättigung und Helligkeit (je 0
 *  bis 100), ungerundet, damit der Weg zurück keine Farbe verschiebt. */
export function hexToHsl(hex: string): { h: number; s: number; l: number } {
  const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255);
  const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min;
  const l = (max + min) / 2;
  if (d === 0) return { h: 0, s: 0, l: l * 100 };
  const s = d / (1 - Math.abs(2 * l - 1));
  const h = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return { h: h * 60, s: s * 100, l: l * 100 };
}

/** Umkehrung von hexToHsl. Der Farbton läuft rund, Sättigung und Helligkeit werden auf 0
 *  bis 100 geklemmt. */
export function hslToHex(h: number, s: number, l: number): string {
  const clamp = (x: number) => Math.min(100, Math.max(0, x)) / 100;
  const hue = ((h % 360) + 360) % 360;
  const sat = clamp(s), light = clamp(l);
  const a = sat * Math.min(light, 1 - light);
  const channel = (n: number) => {
    const k = (n + hue / 30) % 12;
    const v = light - a * Math.max(-1, Math.min(k - 3, 9 - k, 1));
    return Math.round(v * 255).toString(16).padStart(2, '0');
  };
  return `#${channel(0)}${channel(8)}${channel(4)}`;
}
