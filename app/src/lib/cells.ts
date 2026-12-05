// Reine Logik der Karte "Hochvoltakku" (CellCard.svelte): Zahlen formatieren, Mittelwerte,
// schwächste und auffällige Zellen, Achsen und Balken des Diagramms, Texte für Tooltip und
// Screenreader. Ohne Svelte, getestet in cells.test.mjs.
import type { Cell, CellReport } from './types';

// Geschützte Leerzeichen: "4,135 V" bricht nicht zwischen Zahl und Einheit um.
const NB = String.fromCharCode(0xa0);

/** Zahl mit fester Zahl an Nachkommastellen und deutschem Komma. Eine auf null gerundete
 *  negative Zahl verliert ihr Minus ("-0,0" wäre irreführend). */
export function decimal(x: number, digits: number): string {
  const s = x.toFixed(digits);
  return (/^-0(\.0+)?$/.test(s) ? s.slice(1) : s).replace('.', ',');
}

/** Wie `decimal`, aber mit Vorzeichen: "+6", "-22", "0". */
export function signed(x: number, digits: number): string {
  const s = decimal(x, digits);
  return s.startsWith('-') || /^0(,0+)?$/.test(s) ? s : `+${s}`;
}

/** Zellspannung in V, z.B. "4,135 V". */
export function formatVolt(v: number, digits = 3): string {
  return `${decimal(v, digits)}${NB}V`;
}

/** Spannung in V als ganze Millivolt ohne Vorzeichen, z.B. "28 mV" (Spreizung). */
export function formatMv(v: number): string {
  return `${decimal(v * 1000, 0)}${NB}mV`;
}

/** Spannungsabweichung in V als ganze Millivolt mit Vorzeichen, z.B. "-43 mV". */
export function formatSignedMv(v: number): string {
  return `${signed(v * 1000, 0)}${NB}mV`;
}

/** Prozentwert, z.B. "98,5 %". */
export function formatPercent(p: number, digits = 1): string {
  return `${decimal(p, digits)}${NB}%`;
}

/** Prozentabweichung mit Vorzeichen, z.B. "-1,1 %". */
export function formatSignedPercent(p: number, digits = 1): string {
  return `${signed(p, digits)}${NB}%`;
}

/** Kapazität in Ah, z.B. "50,0 Ah". */
export function formatAh(ah: number, digits = 1): string {
  return `${decimal(ah, digits)}${NB}Ah`;
}

/** Temperatur, z.B. "15,7 °C". */
export function formatTemp(t: number, digits = 1): string {
  return `${decimal(t, digits)}${NB}°C`;
}

/** Wert mit Formatierer, oder "kein Wert". */
export function orNone(x: number | null | undefined, fmt: (x: number) => string): string {
  return x === null || x === undefined || !Number.isFinite(x) ? 'kein Wert' : fmt(x);
}

/** Ganze Tage als "vor n Tagen"; 0 heißt beim BMS: weniger als ein Tag. */
export function daysAgo(days: number): string {
  const d = Math.floor(days);
  if (!(d >= 1)) return 'vor weniger als einem Tag';
  return d === 1 ? 'vor 1 Tag' : `vor ${d} Tagen`;
}

/** Sekunden als grobe Zeitspanne zurück: Stunden unter einem Tag, sonst ganze Tage. */
export function secsAgo(secs: number): string {
  if (secs < 3600) return 'vor weniger als einer Stunde';
  if (secs < 86400) {
    const h = Math.floor(secs / 3600);
    return h === 1 ? 'vor 1 Stunde' : `vor ${h} Stunden`;
  }
  return daysAgo(Math.floor(secs / 86400));
}

/** Satz zu den Werten je Zelle und je Fühler, die die Firmware über viele Messungen führt
 *  (Tooltip, Tabelle, Temperaturfühler). Die Kacheln zeigen dagegen die letzte Messung. Ein
 *  Zurücksetzen von Hand (`bms reset`, Weboberfläche) ist nicht erkennbar, deshalb nur die
 *  längste Spanne. Die kleinste Kapazität je Zelle setzt nur der Neustart zurück: `bms reset`
 *  und die Weboberfläche rufen die allgemeine Funktion aus vehicle_bms.cpp auf, die die
 *  Kapazitäten des smart-ED-Moduls (ed_can_poll.cpp) nicht kennt. */
export function statsSinceText(secs: number | null): string {
  const when = secs === null ? '' : ` (${secsAgo(secs)})`;
  return 'Tiefst- und Höchstwerte je Zelle und je Fühler, größte Abweichung und Warnstufe ' +
    `gelten seit dem letzten Neustart des OVMS${when} oder dem letzten Zurücksetzen der ` +
    'Statistik, die kleinste Kapazität je Zelle seit dem Neustart.';
}

/** Alter der letzten Kapazitätsmessung. Den Wert meldet das BMS bei der Abfrage, die App
 *  zählt nichts hinzu: Schläft das Auto (oder ist die Frische unbekannt), gilt er für den
 *  Zeitpunkt der letzten Abfrage, und die Messung ist um diese Zeit älter. */
export function lastMeasText(days: number | null, live: boolean | null): { when: string; qual: string | null } {
  if (days === null) return { when: 'kein Wert', qual: null };
  return { when: daysAgo(days), qual: live === true ? null : '(Stand der letzten Abfrage)' };
}

/** Fußzeile der Karte, immer sichtbar, auch ohne Antwort vom OVMS. */
export const CELLS_DISCLAIMER =
  'Die Werte meldet das Batteriesteuergerät über das OVMS. Sie ersetzen keine Prüfung des ' +
  'Akkus in einer Fachwerkstatt mit Hochvolt-Qualifikation.';

/** Hinweis an der Gesundheit (SOH). */
export const SOH_HINT = 'Schätzung des BMS aus der schwächsten Zelle';

/** Erklärung der Warnstufen (Schwellen aus vehicle_bms.cpp der OVMS-Firmware). */
export const ALERT_NOTE =
  'Warnung und Alarm setzt das OVMS, wenn eine Zelle um mindestens die Standardabweichung ' +
  'plus 30 mV (Warnung) oder plus 50 mV (Alarm) vom Packmittel abweicht. Die Stufe bleibt ' +
  'bis zum Zurücksetzen stehen.';

/** Pille im Kopf der Karte: Frische der Werte. */
export function cellsPill(r: CellReport): { cls: 'ok' | 'sleep'; txt: string } {
  if (!r.available) return { cls: 'sleep', txt: 'keine Antwort vom OVMS' };
  if (r.live === true) return { cls: 'ok', txt: 'aktuell' };
  if (r.live === false) return { cls: 'sleep', txt: 'letzter Stand, Auto schläft' };
  return { cls: 'sleep', txt: 'Frische unbekannt' };
}

/** Warnstufe im Klartext. */
export function alertText(level: number): string {
  if (level <= 0) return 'keine';
  if (level === 1) return 'Warnung';
  if (level === 2) return 'Alarm';
  return `Stufe ${level}`;
}

function mean(xs: (number | null)[]): number | null {
  const ok = xs.filter((x): x is number => x !== null && Number.isFinite(x));
  return ok.length ? ok.reduce((a, b) => a + b, 0) / ok.length : null;
}

/** Packmittel der Zellspannungen: Wert des OVMS, sonst aus den Zellen gerechnet. */
export function voltageMean(r: CellReport): number | null {
  return r.pack.voltage_avg ?? mean(r.cells.map(c => c.voltage));
}

/** Mittlere Kapazität je Zelle in Ah: Wert des OVMS, sonst aus den Zellen gerechnet. */
export function capacityMean(r: CellReport): number | null {
  return r.pack.capacity_avg_ah ?? mean(r.cells.map(c => c.capacity_ah));
}

/** Tiefste und höchste Zellspannung mit Zellnummer und Spreizung (V). Werte des OVMS, wo
 *  vorhanden, sonst aus den Zellen. null, wenn keine Zelle eine Spannung hat. */
export function voltageRange(r: CellReport):
  { min: number; max: number; minCell: number | null; maxCell: number | null; spread: number } | null {
  // Bei Gleichstand gilt die erste Zelle.
  let lowest: { index: number; voltage: number } | null = null;
  let highest: { index: number; voltage: number } | null = null;
  for (const { index, voltage } of r.cells) {
    if (voltage === null) continue;
    if (!lowest || voltage < lowest.voltage) lowest = { index, voltage };
    if (!highest || voltage > highest.voltage) highest = { index, voltage };
  }
  const min = r.pack.voltage_min ?? lowest?.voltage ?? null;
  const max = r.pack.voltage_max ?? highest?.voltage ?? null;
  if (min === null || max === null) return null;
  return {
    min, max, spread: max - min,
    minCell: r.pack.voltage_min_cell ?? lowest?.index ?? null,
    maxCell: r.pack.voltage_max_cell ?? highest?.index ?? null,
  };
}

/** Die `n` schwächsten Zellen nach Kapazität, schwächste zuerst. Bei gleicher Kapazität
 *  (das BMS meldet sie in Stufen) zuerst die mit der kleineren kleinsten Kapazität seit dem
 *  Neustart, dann die kleinere Nummer. Zellen ohne Kapazität zählen nicht. Den Gleichstand
 *  nennen Legende, Liste und Tooltip (`sameCapacity`). */
export function weakestCells(cells: Cell[], n = 3): Cell[] {
  const low = (x: number | null) => x ?? Number.POSITIVE_INFINITY;
  return cells.filter(c => c.capacity_ah !== null)
    .sort((a, b) => low(a.capacity_ah) - low(b.capacity_ah)
      || low(a.capacity_min_ah) - low(b.capacity_min_ah) || a.index - b.index)
    .slice(0, n);
}

/** Rang 1 bis 3 der schwächsten Zellen je Zellnummer. */
export function weakRanks(cells: Cell[]): Map<number, number> {
  return new Map(weakestCells(cells).map((c, i) => [c.index, i + 1]));
}

const RANK_TEXT = ['schwächste Zelle', 'zweitschwächste Zelle', 'drittschwächste Zelle'];

/** Rang als Text, z.B. "zweitschwächste Zelle". */
export function rankText(rank: number): string {
  return RANK_TEXT[rank - 1] ?? `${rank}. schwächste Zelle`;
}

/** Zellnummern als Aufzählung: "Zelle 42", "Zelle 42 und 47", "Zelle 42, 47 und 82". */
export function cellList(indexes: number[]): string {
  if (indexes.length <= 1) return `Zelle ${indexes.join('')}`;
  return `Zelle ${indexes.slice(0, -1).join(', ')} und ${indexes[indexes.length - 1]}`;
}

/** Nummern der anderen Zellen mit genau derselben Kapazität, aufsteigend. Das BMS meldet die
 *  Kapazität in Stufen, gleiche Werte sind deshalb häufig. */
export function sameCapacity(cell: Cell, cells: Cell[]): number[] {
  if (cell.capacity_ah === null) return [];
  return cells.filter(c => c.index !== cell.index && c.capacity_ah === cell.capacity_ah)
    .map(c => c.index).sort((a, b) => a - b);
}

/** Rang mit Gleichstand, z.B. "zweitschwächste Zelle, gleiche Kapazität wie Zelle 42 und 47". */
export function rankWhy(cell: Cell, rank: number, cells: Cell[]): string {
  const same = sameCapacity(cell, cells);
  return rankText(rank) + (same.length ? `, gleiche Kapazität wie ${cellList(same)}` : '');
}

/** Legende der schwächsten Zellen: Anzahl wie hervorgehoben, bei Gleichstand die Regel.
 *  null, wenn keine Zelle eine Kapazität hat (dann trägt kein Balken den Akzent). */
export function weakLegend(cells: Cell[]): string | null {
  const weak = weakestCells(cells);
  if (!weak.length) return null;
  const head = ['schwächste nach Kapazität', 'zwei schwächste nach Kapazität',
    'drei schwächste nach Kapazität'][weak.length - 1];
  const tie = weak.some(c => sameCapacity(c, cells).length > 0);
  return tie ? `${head}, bei Gleichstand nach kleinster Kapazität seit Neustart` : head;
}

/** Hinweis in der Legende, wenn eine der schwächsten Zellen eine Warnstufe trägt: Ihr Balken
 *  hat die Farbe der Warnstufe (`cellTone`). null, wenn keine. */
export function weakWithAlertNote(cells: Cell[]): string | null {
  const ranks = weakRanks(cells);
  const idx = cells.filter(c => c.alert > 0 && ranks.has(c.index)).map(c => c.index).sort((a, b) => a - b);
  if (!idx.length) return null;
  return `${cellList(idx)} ${idx.length === 1 ? 'gehört' : 'gehören'} auch zu den schwächsten (Farbe der Warnstufe)`;
}

/** Hervorhebung eines Balkens: Warnstufe vor Rang. */
export type CellTone = 'normal' | 'weak' | 'warn' | 'alarm';
export function cellTone(cell: Cell, rank: number | undefined): CellTone {
  if (cell.alert >= 2) return 'alarm';
  if (cell.alert === 1) return 'warn';
  return rank ? 'weak' : 'normal';
}

/** Auffällige Zellen: Warnstufe über 0 und die drei schwächsten nach Kapazität. Höchste
 *  Warnstufe zuerst, dann nach Rang, dann nach Nummer. */
export function notableCells(r: CellReport): { cell: Cell; rank: number | null }[] {
  const ranks = weakRanks(r.cells);
  return r.cells.filter(c => c.alert > 0 || ranks.has(c.index))
    .map(cell => ({ cell, rank: ranks.get(cell.index) ?? null }))
    .sort((a, b) => b.cell.alert - a.cell.alert || (a.rank ?? 99) - (b.rank ?? 99) || a.cell.index - b.cell.index);
}

/** Abweichung einer Zelle: Spannung in V vom Packmittel, Kapazität in % vom Mittel. */
export function voltageDev(cell: Cell, avg: number | null): number | null {
  return cell.voltage === null || avg === null ? null : cell.voltage - avg;
}
export function capacityDevPercent(cell: Cell, avg: number | null): number | null {
  return cell.capacity_ah === null || !avg ? null : (cell.capacity_ah / avg - 1) * 100;
}

/** Eine Zeile der Liste "Auffällige Zellen": Spannung mit Abweichung, Kapazität in Ah und %,
 *  größte Abweichung, Warnstufe. */
export function notableParts(cell: Cell, r: CellReport): string[] {
  const vAvg = voltageMean(r);
  const cAvg = capacityMean(r);
  const vDev = voltageDev(cell, vAvg);
  const cDev = capacityDevPercent(cell, cAvg);
  const volt = cell.voltage === null ? 'Spannung: kein Wert'
    : `Spannung ${formatVolt(cell.voltage)}${vDev === null ? '' : ` (${formatSignedMv(vDev)})`}`;
  const cap = cell.capacity_ah === null ? 'Kapazität: kein Wert'
    : `Kapazität ${formatAh(cell.capacity_ah)}${cDev === null ? '' : ` (${formatSignedPercent(cDev)})`}`;
  return [
    volt, cap,
    `größte Abweichung ${orNone(cell.dev_max, formatSignedMv)}`,
    `Warnstufe: ${alertText(cell.alert)}`,
  ];
}

/** Alle Werte einer Zelle für den Tooltip des Balkens, als Paare Bezeichnung/Wert. */
export function cellDetails(cell: Cell, r: CellReport, rank: number | undefined): [string, string][] {
  const vDev = voltageDev(cell, voltageMean(r));
  const cDev = capacityDevPercent(cell, capacityMean(r));
  const rows: [string, string][] = [
    ['Spannung', orNone(cell.voltage, formatVolt) + (vDev === null ? '' : ` (${formatSignedMv(vDev)})`)],
    ['Tiefst / Höchst', `${orNone(cell.voltage_min, formatVolt)} / ${orNone(cell.voltage_max, formatVolt)}`],
    ['größte Abweichung', orNone(cell.dev_max, formatSignedMv)],
    ['Kapazität', orNone(cell.capacity_ah, formatAh) + (cDev === null ? '' : ` (${formatSignedPercent(cDev)})`)],
    ['kleinste Kapazität', orNone(cell.capacity_min_ah, formatAh)],
    ['Warnstufe', alertText(cell.alert)],
  ];
  if (rank) {
    rows.push(['Rang', rankText(rank)]);
    const same = sameCapacity(cell, r.cells);
    if (same.length) rows.push(['gleiche Kapazität wie', cellList(same)]);
  }
  return rows;
}

/** Tooltip als eine Zeile (auch für den Screenreader am Zellwähler). */
export function cellDetailsText(cell: Cell, r: CellReport, rank: number | undefined): string {
  return `Zelle ${cell.index}: ` + cellDetails(cell, r, rank).map(([k, v]) => `${k} ${v}`).join(', ');
}

/** Was das Diagramm zeigt. */
export type CellMode = 'voltage' | 'capacity';

/** Balkenwert je Zelle: Spannung in mV vom Packmittel, Kapazität in % vom Mittel. */
export function barValues(r: CellReport, mode: CellMode): (number | null)[] {
  if (mode === 'voltage') {
    const avg = voltageMean(r);
    return r.cells.map(c => { const d = voltageDev(c, avg); return d === null ? null : d * 1000; });
  }
  const avg = capacityMean(r);
  return r.cells.map(c => capacityDevPercent(c, avg));
}

/** Kann das Diagramm diese Größe zeigen (mindestens eine Zelle mit Wert)? */
export function hasMode(r: CellReport, mode: CellMode): boolean {
  return r.cells.some(c => (mode === 'voltage' ? c.voltage : c.capacity_ah) !== null);
}

/** Nachkommastellen, die ein Achsenschritt braucht (2,5 braucht eine, 10 keine). */
export function stepDecimals(step: number): number {
  for (let d = 0; d < 6; d++) {
    const x = step * 10 ** d;
    if (Math.abs(Math.round(x) - x) < 1e-9) return d;
  }
  return 6;
}

/** Achse mit runden Schritten (1, 2, 2,5, 5 mal Zehnerpotenz), die 0 und alle Werte enthält,
 *  etwa vier Abschnitte. Ohne Spannweite (alle Werte 0 oder keiner) von -1 bis 1, ebenso bei
 *  einem Gleitkomma-Rest als Spannweite (alle Zellen gleich, Mittel selbst gerechnet): Dessen
 *  Schritte fallen beim Runden auf sechs Nachkommastellen zusammen, und das Diagramm teilte
 *  sonst durch null. */
export function niceScale(values: (number | null)[]): { lo: number; hi: number; step: number; ticks: number[] } {
  const none = { lo: -1, hi: 1, step: 1, ticks: [-1, 0, 1] };
  const ok = values.filter((x): x is number => x !== null && Number.isFinite(x));
  const lo = Math.min(0, ...ok);
  const hi = Math.max(0, ...ok);
  if (!(hi > lo)) return none;
  const raw = (hi - lo) / 4;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map(f => f * mag).find(s => s >= raw - 1e-12) ?? 10 * mag;
  const from = Math.floor(lo / step + 1e-9);
  const to = Math.ceil(hi / step - 1e-9);
  const d = stepDecimals(step);
  const ticks: number[] = [];
  for (let k = from; k <= to; k++) ticks.push(Number((k * step).toFixed(d)));
  if (ticks.length < 2 || ticks.some((t, i) => i > 0 && !(t > ticks[i - 1]))) return none;
  return { lo: ticks[0], hi: ticks[ticks.length - 1], step, ticks };
}

/** Beschriftung eines Achsenschritts mit Vorzeichen, z.B. "+10", "0", "-2,5". */
export function tickLabel(t: number, step: number): string {
  return signed(t, stepDecimals(step));
}

/** Umriss eines Balkens von der Nulllinie y0 bis y1 (SVG, y wächst nach unten): eckig an
 *  der Nulllinie, am Datenende mit Radius r gerundet (höchstens halbe Breite und Höhe). */
export function barPath(x: number, w: number, y0: number, y1: number, r = 4): string {
  const h = Math.abs(y1 - y0);
  const rr = Math.max(0, Math.min(r, w / 2, h));
  const f = (n: number) => Number(n.toFixed(2));
  if (y1 <= y0) {
    return `M${f(x)},${f(y0)}V${f(y1 + rr)}A${f(rr)},${f(rr)} 0 0 1 ${f(x + rr)},${f(y1)}` +
      `H${f(x + w - rr)}A${f(rr)},${f(rr)} 0 0 1 ${f(x + w)},${f(y1 + rr)}V${f(y0)}Z`;
  }
  return `M${f(x)},${f(y0)}V${f(y1 - rr)}A${f(rr)},${f(rr)} 0 0 0 ${f(x + rr)},${f(y1)}` +
    `H${f(x + w - rr)}A${f(rr)},${f(rr)} 0 0 0 ${f(x + w)},${f(y1 - rr)}V${f(y0)}Z`;
}

/** Zusammenfassung des Diagramms für Screenreader (aria-label). */
export function chartSummary(r: CellReport, mode: CellMode): string {
  const vals = barValues(r, mode);
  const idx = vals.map((v, i) => [v, r.cells[i].index] as const).filter(([v]) => v !== null) as [number, number][];
  if (!idx.length) return 'Keine Zellwerte für dieses Diagramm.';
  const lo = idx.reduce((m, x) => (x[0] < m[0] ? x : m));
  const hi = idx.reduce((m, x) => (x[0] > m[0] ? x : m));
  const fmt = (v: number) => (mode === 'voltage' ? `${signed(v, 0)}${NB}mV` : formatSignedPercent(v));
  const head = mode === 'voltage'
    ? `Abweichung der ${idx.length} Zellspannungen vom Packmittel ${orNone(voltageMean(r), formatVolt)}`
    : `Abweichung der ${idx.length} Zellkapazitäten vom Mittel ${orNone(capacityMean(r), formatAh)}`;
  const marked = notableCells(r).map(({ cell, rank }) => {
    const why = [cell.alert > 0 ? alertText(cell.alert) : null, rank ? rankWhy(cell, rank, r.cells) : null].filter(Boolean);
    return `Zelle ${cell.index} (${why.join(', ')})`;
  });
  const [low, high] = mode === 'voltage' ? ['tiefste', 'höchste'] : ['kleinste', 'größte'];
  return `${head}: ${low} Zelle ${lo[1]} mit ${fmt(lo[0])}, ${high} Zelle ${hi[1]} mit ${fmt(hi[0])}.` +
    (marked.length ? ` Hervorgehoben: ${marked.join(', ')}.` : '');
}
