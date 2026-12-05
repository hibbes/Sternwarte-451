// Tests fuer die reine Logik der Karte "Hochvoltakku" (cells.ts): Zahlenformat, schwaechste
// und auffaellige Zellen, Achsen und Balken des Diagramms. Die Zellwerte stammen aus den
// echten OVMS-Sitzungen in app/core/testdata (23.10.2026). Laufen mit: npm test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  decimal, signed, formatVolt, formatMv, formatSignedMv, formatPercent, formatSignedPercent,
  formatAh, formatTemp, orNone, daysAgo, secsAgo, statsSinceText, CELLS_DISCLAIMER, SOH_HINT,
  ALERT_NOTE, cellsPill, alertText, voltageMean, capacityMean, voltageRange, weakestCells,
  rankText, cellTone, notableCells, notableParts, cellDetails, cellDetailsText, barValues,
  hasMode, stepDecimals, niceScale, tickLabel, barPath, chartSummary, lastMeasText, cellList,
  sameCapacity, rankWhy, weakLegend, weakWithAlertNote,
} from './cells.ts';

// Geschuetztes Leerzeichen zwischen Zahl und Einheit.
const NB = String.fromCharCode(0xa0);
// Erwartung lesbar mit normalem Leerzeichen schreiben: zwischen Zahl und Einheit wird es
// zum geschuetzten.
const nb = s => s.replace(/(\d) (?=mV|V|%|Ah|°C)/g, `$1${NB}`);

/** CellReport, wie ihn das Backend aus einer Sitzungsdatei baut (Vertrag cells::CellReport).
 *  Nur fuer die Tests: liest die Metrikzeilen und rechnet die Kapazitaet in Ah um. */
function fromSession(name) {
  const text = readFileSync(new URL(`../../core/testdata/${name}`, import.meta.url), 'utf8');
  const m = {};
  for (const line of text.split(/\r*\n/)) {
    const r = line.match(/^([a-z][\w.]*)\s+(\S+)$/);
    if (r) m[r[1]] = r[2];
  }
  const list = k => (m[k] ?? '').replace(/(V|°C|%|Sec)$/, '').split(',').filter(Boolean).map(Number);
  const one = k => (k in m ? list(k)[0] : null);
  const ah = x => (x === undefined || x === null ? null : x / 360);
  const v = list('v.b.c.voltage');
  const vmin = list('v.b.c.voltage.min'), vmax = list('v.b.c.voltage.max');
  const dev = list('v.b.c.voltage.dev.max'), alert = list('v.b.c.voltage.alert');
  const cap = list('xse.v.b.c.capacity'), capMin = list('xse.v.b.c.capacity.min');
  const t = list('v.b.c.temp'), tmin = list('v.b.c.temp.min'), tmax = list('v.b.c.temp.max');
  const talert = list('v.b.c.temp.alert');
  const flags = ['v.e.on', 'v.c.charging', 'xse.v.b.hv.active'].map(k => m[k]).filter(Boolean);
  return {
    available: true,
    live: flags.includes('yes') ? true : flags.length ? false : null,
    cells: v.map((x, i) => ({
      index: i + 1, voltage: x, voltage_min: vmin[i] ?? null, voltage_max: vmax[i] ?? null,
      dev_max: dev[i] ?? null, alert: alert[i] ?? 0, capacity_ah: ah(cap[i]), capacity_min_ah: ah(capMin[i]),
    })),
    temps: t.map((x, i) => ({ index: i + 1, temp: x, min: tmin[i] ?? null, max: tmax[i] ?? null, alert: talert[i] ?? 0 })),
    pack: {
      soc: one('v.b.soc'), real_soc: one('xse.v.b.real.soc'), soh: one('v.b.soh'), hv_voltage: one('v.b.voltage'),
      voltage_avg: one('v.b.p.voltage.avg'), voltage_min: one('v.b.p.voltage.min'), voltage_max: one('v.b.p.voltage.max'),
      voltage_stddev: one('v.b.p.voltage.stddev'), voltage_stddev_max: one('v.b.p.voltage.stddev.max'),
      voltage_min_cell: one('xse.v.b.p.voltage.min.cell'), voltage_max_cell: one('xse.v.b.p.voltage.max.cell'),
      temp_avg: one('v.b.p.temp.avg'), temp_min: one('v.b.p.temp.min'), temp_max: one('v.b.p.temp.max'),
      capacity_avg_ah: ah(one('xse.v.b.p.capacity.avg')),
      capacity_min_cell: one('xse.v.b.p.capacity.min.cell'), capacity_max_cell: one('xse.v.b.p.capacity.max.cell'),
      capacity_quality: one('xse.v.b.p.capacity.quality'), last_meas_days: one('xse.v.b.p.last.meas.days'),
    },
    stats_since_secs: one('m.monotonic'),
  };
}

const AWAKE = fromSession('ovms_cells_awake_session.txt');
const ASLEEP = fromSession('ovms_cells_asleep_session.txt');
const EMPTY_PACK = Object.fromEntries(Object.keys(AWAKE.pack).map(k => [k, null]));
const UNAVAILABLE = { available: false, live: null, cells: [], temps: [], pack: EMPTY_PACK, stats_since_secs: null };
const cell = (index, extra = {}) => ({
  index, voltage: 4.1, voltage_min: 3.4, voltage_max: 4.2, dev_max: 0.01, alert: 0,
  capacity_ah: 50, capacity_min_ah: 47, ...extra,
});

test('Testdaten passen zum Vertrag: 93 Zellen, 9 Fuehler, Frische', () => {
  assert.equal(AWAKE.cells.length, 93);
  assert.equal(AWAKE.temps.length, 9);
  assert.equal(AWAKE.live, true);
  assert.equal(ASLEEP.live, false);
});

test('Zahlen deutsch, ohne "-0", mit Vorzeichen wo verlangt', () => {
  assert.equal(decimal(4.135, 3), '4,135');
  assert.equal(decimal(-0.0004, 3), '0,000');
  assert.equal(decimal(-0.4, 0), '0');
  assert.equal(signed(5.69, 0), '+6');
  assert.equal(signed(-22.3, 0), '-22');
  assert.equal(signed(0.2, 0), '0');
  assert.equal(signed(-0.04, 1), '0,0');
});

test('Einheiten mit geschuetztem Leerzeichen', () => {
  assert.equal(formatVolt(4.135), nb('4,135 V'));
  assert.equal(formatVolt(386.8, 1), nb('386,8 V'));
  assert.equal(formatMv(0.028), nb('28 mV'));
  assert.equal(formatSignedMv(-0.04313), nb('-43 mV'));
  assert.equal(formatSignedMv(0.0132), nb('+13 mV'));
  assert.equal(formatPercent(98.5), nb('98,5 %'));
  assert.equal(formatSignedPercent(-1.089), nb('-1,1 %'));
  assert.equal(formatAh(18002.1 / 360), nb('50,0 Ah'));
  assert.equal(formatTemp(15.67), nb('15,7 °C'));
  assert.equal(orNone(null, formatVolt), 'kein Wert');
  assert.equal(orNone(Number.NaN, formatVolt), 'kein Wert');
});

test('Zeitspannen: Tage seit der Messung und seit dem Start des OVMS', () => {
  assert.equal(daysAgo(0), 'vor weniger als einem Tag');
  assert.equal(daysAgo(1), 'vor 1 Tag');
  assert.equal(daysAgo(6), 'vor 6 Tagen');
  assert.equal(secsAgo(59 * 60), 'vor weniger als einer Stunde');
  assert.equal(secsAgo(3600), 'vor 1 Stunde');
  assert.equal(secsAgo(5 * 3600 + 10), 'vor 5 Stunden');
  assert.equal(secsAgo(86400), 'vor 1 Tag');
  // m.monotonic der echten Sitzung: 2 349 908 s, gut 27 Tage.
  assert.equal(secsAgo(AWAKE.stats_since_secs), 'vor 27 Tagen');
});

test('Hinweis zur Statistik gilt den Werten je Zelle und je Fuehler, mit und ohne Zeitspanne', () => {
  // Die Kacheln zeigen die letzte Messung (v.b.p.voltage.min/max); der Hinweis meint die
  // Werte, die die Firmware je Zelle und je Fuehler ueber viele Messungen fuehrt. Die
  // kleinste Kapazitaet setzt nur der Neustart zurueck (ed_can_poll.cpp).
  assert.equal(statsSinceText(2349908),
    'Tiefst- und Höchstwerte je Zelle und je Fühler, größte Abweichung und Warnstufe gelten seit ' +
    'dem letzten Neustart des OVMS (vor 27 Tagen) oder dem letzten Zurücksetzen der Statistik, ' +
    'die kleinste Kapazität je Zelle seit dem Neustart.');
  assert.match(statsSinceText(null), /seit dem letzten Neustart des OVMS oder dem letzten Zurücksetzen/);
});

test('Letzte Kapazitaetsmessung: bei schlafendem Auto Stand der letzten Abfrage', () => {
  // Das BMS meldet die Tage bei der Abfrage, die App zaehlt nichts hinzu.
  assert.deepEqual(lastMeasText(AWAKE.pack.last_meas_days, AWAKE.live), { when: 'vor weniger als einem Tag', qual: null });
  assert.deepEqual(lastMeasText(ASLEEP.pack.last_meas_days, ASLEEP.live),
    { when: 'vor 6 Tagen', qual: '(Stand der letzten Abfrage)' });
  assert.deepEqual(lastMeasText(6, null), { when: 'vor 6 Tagen', qual: '(Stand der letzten Abfrage)' });
  assert.deepEqual(lastMeasText(null, false), { when: 'kein Wert', qual: null });
});

test('Pille: aktuell, schlafend, unbekannt, keine Antwort', () => {
  assert.deepEqual(cellsPill(AWAKE), { cls: 'ok', txt: 'aktuell' });
  assert.deepEqual(cellsPill(ASLEEP), { cls: 'sleep', txt: 'letzter Stand, Auto schläft' });
  assert.deepEqual(cellsPill({ ...AWAKE, live: null }), { cls: 'sleep', txt: 'Frische unbekannt' });
  assert.deepEqual(cellsPill(UNAVAILABLE), { cls: 'sleep', txt: 'keine Antwort vom OVMS' });
});

test('Warnstufen im Klartext', () => {
  assert.equal(alertText(0), 'keine');
  assert.equal(alertText(1), 'Warnung');
  assert.equal(alertText(2), 'Alarm');
  assert.equal(alertText(3), 'Stufe 3');
});

test('Mittelwerte: Wert des OVMS, sonst aus den Zellen', () => {
  assert.equal(voltageMean(AWAKE), 4.13031);
  assert.ok(Math.abs(capacityMean(AWAKE) - 50.0058) < 1e-3);
  const own = { ...AWAKE, pack: EMPTY_PACK };
  assert.ok(Math.abs(voltageMean(own) - 4.130312) < 1e-5);
  assert.ok(Math.abs(capacityMean(own) - 50.0059) < 1e-3);
  assert.equal(voltageMean(UNAVAILABLE), null);
  // Zellen ohne Wert zaehlen nicht mit.
  const gaps = { ...UNAVAILABLE, cells: [cell(1, { voltage: 4.0 }), cell(2, { voltage: null }), cell(3, { voltage: 4.2 })] };
  assert.ok(Math.abs(voltageMean(gaps) - 4.1) < 1e-9);
});

test('Spannweite der Zellspannungen mit Zellnummern und Spreizung', () => {
  const r = voltageRange(AWAKE);
  assert.equal(r.min, 4.108);
  assert.equal(r.max, 4.136);
  assert.equal(r.minCell, 62);
  assert.equal(r.maxCell, 92);
  assert.equal(formatMv(r.spread), nb('28 mV'));
  const own = voltageRange({ ...AWAKE, pack: EMPTY_PACK });
  assert.deepEqual([own.minCell, own.maxCell], [62, 92]);
  assert.equal(voltageRange(UNAVAILABLE), null);
});

test('Schwaechste Zellen: kleinste Kapazitaet, bei Gleichstand kleinste Kapazitaet seit Neustart', () => {
  // Wach: 63 allein am kleinsten, dann sechs Zellen mit 17847 (= 49,58 Ah); davon hat 62
  // die kleinste Kapazitaet seit dem Neustart (capacity_min_ah), dann 75.
  assert.deepEqual(weakestCells(AWAKE.cells).map(c => c.index), [63, 62, 75]);
  // Schlafend (aeltere Messung): wie im Backlog notiert, 63, 62, 93.
  assert.deepEqual(weakestCells(ASLEEP.cells).map(c => c.index), [63, 62, 93]);
  // Gleichstand ohne Unterschied im Tiefstwert: kleinere Nummer zuerst; ohne Kapazitaet nie.
  const same = [cell(5), cell(2), cell(9, { capacity_ah: null }), cell(7, { capacity_min_ah: null })];
  assert.deepEqual(weakestCells(same).map(c => c.index), [2, 5, 7]);
  assert.deepEqual(weakestCells([]), []);
  assert.equal(rankText(1), 'schwächste Zelle');
  assert.equal(rankText(3), 'drittschwächste Zelle');
});

test('Gleichstand der Kapazitaet: sichtbar in Liste, Tooltip und Legende', () => {
  const c = i => AWAKE.cells[i - 1];
  // Wach: 62 und 75 teilen ihre Kapazitaet mit vier grauen Zellen, 63 liegt allein.
  assert.deepEqual(sameCapacity(c(62), AWAKE.cells), [42, 47, 75, 82, 84]);
  assert.deepEqual(sameCapacity(c(75), AWAKE.cells), [42, 47, 62, 82, 84]);
  assert.deepEqual(sameCapacity(c(63), AWAKE.cells), []);
  assert.deepEqual(sameCapacity(cell(1, { capacity_ah: null }), [cell(2, { capacity_ah: null })]), []);
  assert.equal(cellList([42]), 'Zelle 42');
  assert.equal(cellList([42, 47]), 'Zelle 42 und 47');
  assert.equal(cellList([42, 47, 75, 82, 84]), 'Zelle 42, 47, 75, 82 und 84');
  assert.equal(rankWhy(c(62), 2, AWAKE.cells), 'zweitschwächste Zelle, gleiche Kapazität wie Zelle 42, 47, 75, 82 und 84');
  assert.equal(rankWhy(c(63), 1, AWAKE.cells), 'schwächste Zelle');
  assert.equal(weakLegend(AWAKE.cells), 'drei schwächste nach Kapazität, bei Gleichstand nach kleinster Kapazität seit Neustart');
  // Schlafend: 63, 62, 93 liegen jede fuer sich (32, 64, 66 dahinter gleichauf, aber ohne Rang).
  assert.deepEqual(weakestCells(ASLEEP.cells).map(x => sameCapacity(x, ASLEEP.cells)), [[], [], []]);
  assert.equal(weakLegend(ASLEEP.cells), 'drei schwächste nach Kapazität');
  // Weniger als drei Zellen mit Kapazitaet, oder keine: Legende passt zu den Balken.
  assert.equal(weakLegend([cell(1, { capacity_ah: 49 }), cell(2, { capacity_ah: null })]), 'schwächste nach Kapazität');
  assert.equal(weakLegend([cell(1, { capacity_ah: 49 }), cell(2)]), 'zwei schwächste nach Kapazität');
  assert.equal(weakLegend(AWAKE.cells.map(x => ({ ...x, capacity_ah: null }))), null);
});

test('Legende nennt eine schwache Zelle, deren Balken die Warnstufe zeigt', () => {
  assert.equal(weakWithAlertNote(AWAKE.cells), 'Zelle 63 gehört auch zu den schwächsten (Farbe der Warnstufe)');
  const two = AWAKE.cells.map(x => (x.index === 75 ? { ...x, alert: 2 } : x));
  assert.equal(weakWithAlertNote(two), 'Zelle 63 und 75 gehören auch zu den schwächsten (Farbe der Warnstufe)');
  const quiet = AWAKE.cells.map(x => ({ ...x, alert: 0 }));
  assert.equal(weakWithAlertNote(quiet), null);
  // Warnstufe ohne Rang: kein Hinweis.
  assert.equal(weakWithAlertNote(AWAKE.cells.map(x => ({ ...x, alert: x.index === 10 ? 1 : 0 }))), null);
});

test('Hervorhebung: Warnstufe vor Rang', () => {
  assert.equal(cellTone(cell(1, { alert: 2 }), 1), 'alarm');
  assert.equal(cellTone(cell(1, { alert: 1 }), undefined), 'warn');
  assert.equal(cellTone(cell(1), 2), 'weak');
  assert.equal(cellTone(cell(1), undefined), 'normal');
});

test('Auffaellige Zellen der echten Sitzung: 63 mit Warnung und schwaechste, dann 62, 75', () => {
  const rows = notableCells(AWAKE);
  assert.deepEqual(rows.map(r => [r.cell.index, r.cell.alert, r.rank]), [[63, 1, 1], [62, 0, 2], [75, 0, 3]]);
  assert.deepEqual(notableParts(rows[0].cell, AWAKE), [
    nb('Spannung 4,110 V (-20 mV)'), nb('Kapazität 49,5 Ah (-1,1 %)'),
    nb('größte Abweichung -43 mV'), 'Warnstufe: Warnung',
  ]);
  // Eine Zelle mit Alarm, die nicht zu den schwaechsten gehoert, steht ganz oben.
  const alarm = { ...AWAKE, cells: AWAKE.cells.map(c => (c.index === 10 ? { ...c, alert: 2 } : c)) };
  assert.deepEqual(notableCells(alarm).map(r => r.cell.index), [10, 63, 62, 75]);
});

test('Zeile und Tooltip einer Zelle ohne Werte sagen "kein Wert"', () => {
  const empty = { index: 4, voltage: null, voltage_min: null, voltage_max: null, dev_max: null,
    alert: 0, capacity_ah: null, capacity_min_ah: null };
  assert.deepEqual(notableParts(empty, AWAKE), ['Spannung: kein Wert', 'Kapazität: kein Wert',
    'größte Abweichung kein Wert', 'Warnstufe: keine']);
  assert.deepEqual(cellDetails(empty, AWAKE, undefined).map(([, v]) => v),
    ['kein Wert', 'kein Wert / kein Wert', 'kein Wert', 'kein Wert', 'kein Wert', 'keine']);
});

test('Tooltip einer Zelle nennt alle Werte', () => {
  const c63 = AWAKE.cells[62];
  assert.deepEqual(cellDetails(c63, AWAKE, 1), [
    ['Spannung', nb('4,110 V (-20 mV)')],
    ['Tiefst / Höchst', nb('3,404 V / 4,183 V')],
    ['größte Abweichung', nb('-43 mV')],
    ['Kapazität', nb('49,5 Ah (-1,1 %)')],
    ['kleinste Kapazität', nb('44,9 Ah')],
    ['Warnstufe', 'Warnung'],
    ['Rang', 'schwächste Zelle'],
  ]);
  assert.match(cellDetailsText(c63, AWAKE, 1), /^Zelle 63: Spannung 4,110.V/);
  // Rang bei Gleichstand: der Tooltip nennt die Zellen mit derselben Kapazitaet.
  assert.deepEqual(cellDetails(AWAKE.cells[61], AWAKE, 2).slice(-2), [
    ['Rang', 'zweitschwächste Zelle'],
    ['gleiche Kapazität wie', 'Zelle 42, 47, 75, 82 und 84'],
  ]);
  // Ohne Rang kein Hinweis, auch wenn andere Zellen dieselbe Kapazitaet haben.
  assert.ok(!cellDetails(AWAKE.cells[41], AWAKE, undefined).some(([k]) => k === 'gleiche Kapazität wie'));
});

test('Balkenwerte: Spannung in mV vom Packmittel, Kapazitaet in % vom Mittel', () => {
  const mv = barValues(AWAKE, 'voltage');
  assert.equal(mv.length, 93);
  assert.ok(Math.abs(mv[61] - (4.108 - 4.13031) * 1000) < 1e-9);
  const pct = barValues(AWAKE, 'capacity');
  assert.ok(Math.abs(pct[62] - (17806 / 18002.1 - 1) * 100) < 1e-6);
  assert.equal(hasMode(AWAKE, 'voltage'), true);
  assert.equal(hasMode(UNAVAILABLE, 'capacity'), false);
  const noCap = { ...AWAKE, cells: AWAKE.cells.map(c => ({ ...c, capacity_ah: null })) };
  assert.equal(hasMode(noCap, 'capacity'), false);
  assert.ok(barValues(noCap, 'capacity').every(x => x === null));
});

test('Achse mit runden Schritten, immer mit der Nulllinie', () => {
  assert.deepEqual(niceScale(barValues(AWAKE, 'voltage')).ticks, [-30, -20, -10, 0, 10]);
  assert.deepEqual(niceScale(barValues(AWAKE, 'capacity')).ticks, [-2, -1, 0, 1, 2]);
  assert.deepEqual(niceScale([0, 9]).ticks, [0, 2.5, 5, 7.5, 10]);
  assert.deepEqual(niceScale([1, 3]).ticks, [0, 1, 2, 3]);
  assert.deepEqual(niceScale([-0.04, 0.02]).ticks, [-0.04, -0.02, 0, 0.02]);
  // Ohne Spannweite oder ohne Werte: -1 bis 1, nie NaN.
  assert.deepEqual(niceScale([0, 0]).ticks, [-1, 0, 1]);
  assert.deepEqual(niceScale([null]).ticks, [-1, 0, 1]);
  // Gleitkomma-Rest als Spannweite: Die Schritte fielen beim Runden zusammen (lo = hi = 0,
  // das Diagramm teilte durch null). Auch dann -1 bis 1.
  for (const v of [[0, 1e-12], [0, 8.9e-13], [0, 1e-7], [-1e-7, 0], [0, 1e-6]]) {
    const s = niceScale(v);
    assert.deepEqual(s.ticks, [-1, 0, 1], String(v));
    assert.ok(s.hi > s.lo, String(v));
  }
  // Der Fall aus der Pruefung: 93 Zellen zu je 4,13 V, 50 Ah, ohne Packmittel des OVMS.
  // Das selbst gerechnete Mittel weicht im Gleitkomma ab, die Balken liegen bei etwa 1e-12.
  const flat = { ...AWAKE, pack: EMPTY_PACK,
    cells: AWAKE.cells.map(c => ({ ...c, voltage: 4.13, capacity_ah: 17847 / 360 })) };
  for (const mode of ['voltage', 'capacity']) {
    const s = niceScale(barValues(flat, mode));
    assert.ok(s.hi > s.lo, mode);
    assert.deepEqual(s.ticks, [-1, 0, 1], mode);
  }
  assert.equal(stepDecimals(2.5), 1);
  assert.equal(stepDecimals(10), 0);
  assert.equal(stepDecimals(0.02), 2);
  assert.equal(tickLabel(-20, 10), '-20');
  assert.equal(tickLabel(0, 10), '0');
  assert.equal(tickLabel(2.5, 2.5), '+2,5');
});

test('Balkenumriss: eckig an der Nulllinie, gerundet am Datenende', () => {
  // Nach oben (positiver Wert): Bogen oben, Radius auf halbe Breite begrenzt.
  assert.equal(barPath(0, 4, 100, 50), 'M0,100V52A2,2 0 0 1 2,50H2A2,2 0 0 1 4,52V100Z');
  // Nach unten (negativer Wert): Bogen unten, Radius 4.
  assert.equal(barPath(10, 8, 100, 130), 'M10,100V126A4,4 0 0 0 14,130H14A4,4 0 0 0 18,126V100Z');
  // Sehr kurzer Balken: Radius hoechstens die Hoehe.
  assert.equal(barPath(0, 8, 100, 101), 'M0,100V100A1,1 0 0 0 1,101H7A1,1 0 0 0 8,100V100Z');
});

test('Zusammenfassung fuer Screenreader nennt Extreme und Hervorhebungen', () => {
  assert.equal(chartSummary(AWAKE, 'voltage'),
    `Abweichung der 93 Zellspannungen vom Packmittel 4,130${NB}V: tiefste Zelle 62 mit -22${NB}mV, ` +
    `höchste Zelle 92 mit +6${NB}mV. Hervorgehoben: Zelle 63 (Warnung, schwächste Zelle), ` +
    'Zelle 62 (zweitschwächste Zelle, gleiche Kapazität wie Zelle 42, 47, 75, 82 und 84), ' +
    'Zelle 75 (drittschwächste Zelle, gleiche Kapazität wie Zelle 42, 47, 62, 82 und 84).');
  assert.match(chartSummary(AWAKE, 'capacity'),
    /^Abweichung der 93 Zellkapazitäten vom Mittel 50,0.Ah: kleinste Zelle 63 mit -1,1.%, größte Zelle 22 mit \+1,2.%\./);
  assert.equal(chartSummary(UNAVAILABLE, 'voltage'), 'Keine Zellwerte für dieses Diagramm.');
});

test('Feste Texte: Fusszeile und Hinweise wie vorgegeben', () => {
  assert.equal(CELLS_DISCLAIMER, 'Die Werte meldet das Batteriesteuergerät über das OVMS. Sie ersetzen '
    + 'keine Prüfung des Akkus in einer Fachwerkstatt mit Hochvolt-Qualifikation.');
  assert.equal(SOH_HINT, 'Schätzung des BMS aus der schwächsten Zelle');
  assert.match(ALERT_NOTE, /Standardabweichung plus 30 mV \(Warnung\) oder plus 50 mV \(Alarm\)/);
});

test('Keine Gedankenstriche in den Texten der Zellkarte', () => {
  for (const rel of ['./cells.ts', './components/CellCard.svelte']) {
    const src = readFileSync(new URL(rel, import.meta.url), 'utf8');
    assert.doesNotMatch(src, /[\u2013\u2014]/, rel);
  }
});
