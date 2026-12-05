// Reine Logik der Karte "Ladevorgänge" (ChargeCard.svelte): Zeiten und Zahlen formatieren,
// Achsen und Pfade der SVG-Diagramme (Lücken trennen die Linien), Zeilen der Liste und die
// festen Texte. Ohne Svelte, getestet in charge.test.mjs.
import type { FetchedFile, FetchReport, SessionOut, TrendPoint } from './types';

// Zahlenformate wie in cells.ts. Kein Import von dort: die Tests laden diese Datei mit dem
// Node-Testlauf, der Endungen verlangt, die der Typprüfer hier nicht zulässt.
/** Zahl mit festen Nachkommastellen und deutschem Komma, ohne "-0". */
export function decimal(x: number, digits: number): string {
  const s = x.toFixed(digits);
  return (/^-0(\.0+)?$/.test(s) ? s.slice(1) : s).replace('.', ',');
}
/** Wert mit Formatierer, oder "kein Wert". */
export function orNone(x: number | null | undefined, fmt: (x: number) => string): string {
  return x === null || x === undefined || !Number.isFinite(x) ? 'kein Wert' : fmt(x);
}
const formatTemp = (t: number) => `${decimal(t, 1)}${String.fromCharCode(0xa0)}°C`;

const NB = String.fromCharCode(0xa0);
const NONE = 'kein Wert';

/** Feste Zeile unter den Diagrammen: ehrlich über das, was das OVMS nicht liefert. */
export const CHARGE_FOOTER =
  'Gemessen am Akku. Netzseite und Wirkungsgrad liefert das OVMS bei diesem Fahrzeug nicht.';
/** Statt der Zelldiagramme, wenn das Batteriesteuergerät beim Laden nichts geliefert hat
 *  (keine Entwarnung ohne Antwort, ADR 0014). */
export const NO_CELLS_HINT =
  'Keine Zellwerte: Das Batteriesteuergerät hat beim Laden nicht geantwortet.';
export const EMPTY_TEXT = 'Noch keine Ladevorgänge. „Ladevorgänge“ holt sie vom OVMS.';
export const TREND_EMPTY = 'Noch kein Ladevorgang mit Zellwerten bei etwa 80 %.';

/** Dauer in Minuten als "42 min" oder "1 h 25 min". */
export function formatDuration(minutes: number | null | undefined): string {
  if (minutes === null || minutes === undefined || !Number.isFinite(minutes)) return NONE;
  const total = Math.max(0, Math.round(minutes));
  if (total < 60) return `${total}${NB}min`;
  return `${Math.floor(total / 60)}${NB}h ${total % 60}${NB}min`;
}

/** Unix-Sekunden als "05.12.2026, 12:40 Uhr" in der Zeitzone des Rechners (tz: IANA-Name,
 *  für Tests). */
export function formatStart(t: number, tz?: string): string {
  const parts = new Intl.DateTimeFormat('de-DE', {
    timeZone: tz, day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit',
    minute: '2-digit', hourCycle: 'h23',
  }).formatToParts(new Date(t * 1000));
  const g = (type: string) => parts.find(p => p.type === type)?.value ?? '';
  return `${g('day')}.${g('month')}.${g('year')}, ${g('hour')}:${g('minute')} Uhr`;
}

export interface Axis {
  lo: number; hi: number; ticks: number[];
  /** Pixel für einen Wert: senkrecht oben = hi, unten = lo; waagerecht links = lo. */
  pos: (v: number) => number;
}

/** Achse mit runden Schritten um die Werte, auf `size` Pixel abgebildet. vertical: y wächst
 *  nach unten, der größte Wert liegt bei 0. Ohne Werte oder bei gleichen Werten eine kleine
 *  Spanne um den Wert (nie durch null teilen). */
export function scale(values: (number | null)[], size: number, vertical = true): Axis {
  const ok = values.filter((x): x is number => x !== null && Number.isFinite(x));
  let lo = ok.length ? Math.min(...ok) : 0;
  let hi = ok.length ? Math.max(...ok) : 1;
  if (!(hi > lo)) { lo -= 1; hi += 1; }
  const raw = (hi - lo) / 4;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map(f => f * mag).find(s => s >= raw - 1e-12) ?? 10 * mag;
  const from = Math.floor(lo / step + 1e-9);
  const to = Math.ceil(hi / step - 1e-9);
  const digits = Math.max(0, -Math.floor(Math.log10(step) + 1e-9));
  const ticks: number[] = [];
  for (let k = from; k <= to; k++) ticks.push(Number((k * step).toFixed(digits + 1)));
  lo = ticks[0]; hi = ticks[ticks.length - 1];
  const span = hi - lo;
  return {
    lo, hi, ticks,
    pos: v => (vertical ? (hi - v) / span : (v - lo) / span) * size,
  };
}

/** Beschriftung einer Achsenmarke mit deutschem Komma. */
export function tickText(v: number): string {
  return decimal(v, Number.isInteger(v) ? 0 : 1);
}

export interface Pt { t: number; x: number; y: number }

/** Teilt eine Punktfolge in Linienstücke: an jeder Lücke (Ende des Vorgängers, Beginn) und
 *  an jedem fehlenden Punkt (null) beginnt ein neues Stück. Eine Lücke gilt für zwei
 *  aufeinanderfolgende Punkte, die sie überspannen (auch wenn keiner genau auf ihrem Rand liegt). */
export function splitByGaps(pts: (Pt | null)[], gaps: [number, number][]): [number, number][][] {
  const out: [number, number][][] = [];
  let cur: [number, number][] = [];
  let prev: Pt | null = null;
  for (const p of pts) {
    if (p === null) {
      if (cur.length) out.push(cur);
      cur = []; prev = null;
      continue;
    }
    if (prev && gaps.some(([from, to]) => prev!.t < to && p.t > from)) {
      if (cur.length) out.push(cur);
      cur = [];
    }
    cur.push([p.x, p.y]);
    prev = p;
  }
  if (cur.length) out.push(cur);
  return out;
}

const r1 = (n: number) => String(Math.round(n * 10) / 10);

/** SVG-Pfad aus Linienstücken: "M x,y L x,y" je Stück; ein einzelner Punkt wird "h0" (mit
 *  runder Linienkappe ein Punkt). */
export function pathD(parts: [number, number][][]): string {
  return parts.map(seg => {
    if (!seg.length) return '';
    const [x0, y0] = seg[0];
    if (seg.length === 1) return `M${r1(x0)},${r1(y0)}h0`;
    return `M${r1(x0)},${r1(y0)}` + seg.slice(1).map(([x, y]) => `L${r1(x)},${r1(y)}`).join('');
  }).join('');
}

/** Ein Ladevorgang hat Zellwerte, wenn mindestens ein Zellvektor vorliegt. */
export function hasCells(s: SessionOut): boolean {
  return s.cells.length > 0;
}

/** Hinweis bei einem Ladevorgang ohne E-Zeile. */
export function openHint(s: SessionOut): string | null {
  return s.closed ? null : 'Ohne Abschluss: läuft noch oder wurde unterbrochen. Die Werte reichen bis zum letzten Messpunkt.';
}

const unit = (x: number | null, digits: number, u: string) =>
  orNone(x, v => `${decimal(v, digits)}${NB}${u}`);

export interface Row {
  key: number; date: string; duration: string; soc: string; kwh: string; kwMax: string;
  spread: string; hint: string | null;
}

/** Zeile der Liste: Datum, Dauer, Ladestand von bis, kWh, höchste Leistung, Zellspanne am Ende. */
export function sessionRow(s: SessionOut, tz?: string): Row {
  const pct = (x: number | null) => orNone(x, v => `${decimal(v, 0)}${NB}%`);
  return {
    key: s.start,
    date: formatStart(s.start, tz),
    duration: formatDuration(s.minutes),
    soc: `${pct(s.soc_from)} bis ${pct(s.soc_to)}`,
    kwh: unit(s.kwh, 1, 'kWh'),
    kwMax: unit(s.kw_max, 1, 'kW'),
    spread: hasCells(s) ? unit(s.spread_end_mv, 0, 'mV') : 'keine Zellwerte',
    hint: openHint(s),
  };
}

/** Meldung nach dem Holen, z.B. "3 Ladevorgänge geholt, 2 auf dem OVMS aufgeräumt." */
export function cleanupText(fetched: FetchedFile[], removed: string[]): string {
  const n = fetched.length;
  const got = n === 0 ? 'Keine neuen Ladevorgänge geholt'
    : `${n} ${n === 1 ? 'Ladevorgang' : 'Ladevorgänge'} geholt`;
  return removed.length > 0 ? `${got}, ${removed.length} auf dem OVMS aufgeräumt.` : `${got}.`;
}

export interface Line { tone: 'ok' | 'bad' | 'warn' | 'muted'; text: string }

/** Zeilen zum Ergebnis des Holens. Ohne Antwort vom OVMS steht nie eine Erfolgsmeldung da; die
 *  Notiz des Backends steht unverändert. */
export function fetchLines(f: FetchReport): Line[] {
  if (!f.available) {
    return [{ tone: 'bad', text: f.note ?? 'Das OVMS hat nicht geantwortet. Es kam nichts an.' }];
  }
  const out: Line[] = [];
  // Passt eine lokale Kopie nicht zur Liste, gibt es keine grüne Entwarnung ohne Neues.
  const mismatch = f.mismatch ?? [];
  if (!(mismatch.length > 0 && f.fetched.length === 0 && f.removed.length === 0)) {
    out.push(f.listed === 0 && f.fetched.length === 0
      ? { tone: 'muted', text: 'Auf dem OVMS lagen keine Ladedateien.' }
      : { tone: 'ok', text: cleanupText(f.fetched, f.removed) });
  }
  if (mismatch.length > 0) {
    const n = mismatch.length;
    out.push({
      tone: 'warn',
      text: `${n} ${n === 1 ? 'Ladedatei passt' : 'Ladedateien passen'} nicht zur Größe auf dem OVMS und ` +
        `${n === 1 ? 'wurde' : 'wurden'} nicht aufgeräumt: ${mismatch.join(', ')}.`,
    });
  }
  if (f.failed.length) {
    out.push({ tone: 'bad', text: `Nicht lesbar oder nicht aufgeräumt: ${f.failed.join(', ')}.` });
  }
  if (f.more) {
    out.push({ tone: 'muted', text: 'Weitere Ladedateien liegen noch auf dem OVMS. Bitte noch einmal holen.' });
  }
  if (f.note) out.push({ tone: 'muted', text: f.note });
  return out;
}

/** Fünf schwächste Zellen: Nummer und Abweichung vom Mittel, tiefste zuerst. */
export function weakTable(s: SessionOut): { cell: string; dev: string }[] {
  return s.weakest.map(([cell, dev]) => ({
    cell: String(cell),
    dev: `${dev > 0 ? '+' : ''}${decimal(dev, 0)}${NB}mV`,
  }));
}

/** Höchste Temperaturen des Ladevorgangs. */
export function temperatureRows(s: SessionOut): { label: string; value: string }[] {
  const t = (x: number | null) => orNone(x, v => formatTemp(v));
  return [
    { label: 'Akku', value: t(s.temp_max) },
    { label: 'Ladegerät', value: t(s.charger_plate_max) },
    { label: 'Ladesteckdose', value: t(s.charger_socket_max) },
  ];
}

/** Verlauf bei 80 %: je eine Linie für die drei Zellen mit der tiefsten mittleren Abweichung
 *  über alle Punkte (Zellnummer 1-basiert, Werte in Reihenfolge der Punkte). */
export function trendLines(trend: TrendPoint[]): { cell: number; values: number[] }[] {
  if (!trend.length) return [];
  const n = Math.max(...trend.map(p => p.dev_mv.length));
  const mean = (i: number) => {
    const v = trend.map(p => p.dev_mv[i]).filter(x => x !== undefined);
    return v.length ? v.reduce((a, b) => a + b, 0) / v.length : Infinity;
  };
  return Array.from({ length: n }, (_, i) => i)
    .sort((a, b) => mean(a) - mean(b) || a - b)
    .slice(0, 3)
    .map(i => ({ cell: i + 1, values: trend.map(p => p.dev_mv[i]) }));
}
