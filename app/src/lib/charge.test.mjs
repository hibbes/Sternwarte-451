// Tests fuer die Logik der Karte "Ladevorgaenge" (ChargeCard.svelte): Formate, Achsen,
// Pfade mit Luecken, Zeilen, Texte. Alle Werte sind erfunden. Aufruf: npm test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  formatDuration, formatStart, scale, splitByGaps, pathD, sessionRow, hasCells, openHint,
  cleanupText, fetchLines, weakTable, temperatureRows, trendLines, CHARGE_FOOTER, NO_CELLS_HINT,
  EMPTY_TEXT,
} from './charge.ts';

const NB = String.fromCharCode(0xa0);

const session = (o = {}) => ({
  start: 1796474400, minutes: 85, soc_from: 41, soc_to: 80, real_soc_from: 40, real_soc_to: 79,
  kwh: 12.34, kw_mean: 6.2, kw_max: 7.1, spread_start_mv: 12, spread_50_mv: 9, spread_end_mv: 18,
  weakest: [[63, -43], [62, -30], [75, -22], [42, -10], [47, -8]],
  temp_max: 24.5, charger_plate_max: 40, charger_socket_max: null, closed: true,
  files: ['20261205-1051.csv'], series: [], cells: [{ t: 1, soc: 50, min: 3700, mean: 3720, max: 3730 }],
  gaps: [], ...o,
});

test('Dauer: Minuten, Stunden und Minuten, ohne Wert', () => {
  assert.equal(formatDuration(42), `42${NB}min`);
  assert.equal(formatDuration(60), `1${NB}h 0${NB}min`);
  assert.equal(formatDuration(85.4), `1${NB}h 25${NB}min`);
  assert.equal(formatDuration(0), `0${NB}min`);
  assert.equal(formatDuration(null), 'kein Wert');
});

test('Startzeit: Datum und Uhrzeit nach deutscher Schreibweise', () => {
  assert.equal(formatStart(1796474400, 'UTC'), '05.12.2026, 12:40 Uhr');
  assert.equal(formatStart(1796474400, 'Europe/Berlin'), '05.12.2026, 13:40 Uhr');
});

test('Achse: runde Schritte um die Daten, y waechst nach unten', () => {
  const s = scale([3700, 3772], 100);
  assert.ok(s.lo <= 3700 && s.hi >= 3772);
  assert.ok(s.ticks.length >= 3);
  assert.equal(s.pos(s.hi), 0);
  assert.equal(s.pos(s.lo), 100);
  const x = scale([10, 50], 200, false);
  assert.equal(x.pos(x.lo), 0);
  assert.equal(x.pos(x.hi), 200);
});

test('Achse: gleiche Werte und keine Werte brechen nicht', () => {
  const same = scale([5, 5], 100);
  assert.ok(same.hi > same.lo);
  assert.ok(Number.isFinite(same.pos(5)));
  const none = scale([], 100);
  assert.ok(none.hi > none.lo);
});

test('Luecke erzeugt getrennte Pfade', () => {
  const pts = [{ t: 0, x: 0, y: 1 }, { t: 60, x: 10, y: 2 }, { t: 360, x: 20, y: 3 }, { t: 420, x: 30, y: 4 }];
  const parts = splitByGaps(pts, [[60, 360]]);
  assert.equal(parts.length, 2);
  assert.deepEqual(parts.map(p => p.length), [2, 2]);
  assert.equal(pathD(parts), 'M0,1L10,2M20,3L30,4');
  assert.equal(splitByGaps(pts, []).length, 1);
});

test('Luecke zwischen Zellvektoren, die nicht genau auf den Raendern liegen', () => {
  const pts = [{ t: 50, x: 0, y: 0 }, { t: 400, x: 5, y: 5 }];
  assert.equal(splitByGaps(pts, [[60, 360]]).length, 2);
});

test('Fehlender Wert trennt die Linie, ein einzelner Punkt bleibt sichtbar', () => {
  const pts = [{ t: 0, x: 0, y: 1 }, null, { t: 120, x: 4, y: 2 }, { t: 180, x: 8, y: 3 }];
  const parts = splitByGaps(pts, []);
  assert.equal(parts.length, 2);
  assert.equal(pathD(parts), 'M0,1h0M4,2L8,3');
  assert.equal(pathD([]), '');
});

test('Zeile der Liste: Datum, Dauer, Ladestand, kWh, Spitzenleistung, Zellspanne', () => {
  const r = sessionRow(session(), 'UTC');
  assert.equal(r.key, 1796474400);
  assert.equal(r.date, '05.12.2026, 12:40 Uhr');
  assert.equal(r.duration, `1${NB}h 25${NB}min`);
  assert.equal(r.soc, `41${NB}% bis 80${NB}%`);
  assert.equal(r.kwh, `12,3${NB}kWh`);
  assert.equal(r.kwMax, `7,1${NB}kW`);
  assert.equal(r.spread, `18${NB}mV`);
  assert.equal(r.hint, null);
});

test('Zeile ohne Zellwerte und ohne Angaben: "kein Wert", Zellhinweis', () => {
  const s = session({ cells: [], spread_end_mv: null, weakest: [], soc_to: null, kwh: null, kw_max: null, minutes: null });
  const r = sessionRow(s, 'UTC');
  assert.equal(r.spread, 'keine Zellwerte');
  assert.equal(r.kwh, 'kein Wert');
  assert.equal(r.soc, `41${NB}% bis kein Wert`);
  assert.equal(hasCells(s), false);
  assert.equal(hasCells(session()), true);
});

test('Offener Ladevorgang: Hinweis "laeuft noch oder wurde unterbrochen"', () => {
  assert.equal(openHint(session()), null);
  assert.match(openHint(session({ closed: false })), /läuft noch oder wurde unterbrochen/);
  assert.match(sessionRow(session({ closed: false }), 'UTC').hint, /läuft noch oder wurde unterbrochen/);
});

test('Aufraeum-Meldung', () => {
  const f = n => Array.from({ length: n }, (_, i) => ({ name: `f${i}.csv`, text: '', final_copy: true }));
  assert.equal(cleanupText(f(3), ['a', 'b']), '3 Ladevorgänge geholt, 2 auf dem OVMS aufgeräumt.');
  assert.equal(cleanupText(f(1), []), '1 Ladevorgang geholt.');
  assert.equal(cleanupText([], []), 'Keine neuen Ladevorgänge geholt.');
  assert.equal(cleanupText([], ['a']), 'Keine neuen Ladevorgänge geholt, 1 auf dem OVMS aufgeräumt.');
});

const report = (o = {}) => ({ available: true, listed: 3, removed: [], fetched: [], failed: [], mismatch: [], more: false, note: null, ...o });

test('Holen ohne Antwort liest sich nie wie Erfolg, die Notiz steht unveraendert da', () => {
  const lines = fetchLines(report({ available: false, listed: 0, note: 'Keine Antwort vom OVMS.' }));
  assert.deepEqual(lines, [{ tone: 'bad', text: 'Keine Antwort vom OVMS.' }]);
  const bare = fetchLines(report({ available: false }));
  assert.equal(bare.length, 1);
  assert.equal(bare[0].tone, 'bad');
  assert.doesNotMatch(bare[0].text, /geholt/);
});

test('Holen mit Antwort: Meldung, Fehlschlaege, weitere Dateien, Notiz', () => {
  const f = [{ name: 'a.csv', text: 'GANZER INHALT', final_copy: true }];
  const lines = fetchLines(report({ fetched: f, removed: ['x.csv'], failed: ['b.csv'], more: true, note: 'Notiz.' }));
  assert.deepEqual(lines.map(l => l.tone), ['ok', 'bad', 'muted', 'muted']);
  assert.equal(lines[0].text, '1 Ladevorgang geholt, 1 auf dem OVMS aufgeräumt.');
  assert.match(lines[1].text, /b\.csv/);
  assert.match(lines[2].text, /noch einmal/);
  assert.equal(lines[3].text, 'Notiz.');
  assert.ok(!lines.some(l => l.text.includes('GANZER INHALT')));
  assert.equal(fetchLines(report({ listed: 0 }))[0].text, 'Auf dem OVMS lagen keine Ladedateien.');
});

test('Abweichende Groesse einer lokalen Kopie: gelbe Zeile mit Anzahl statt gruener Entwarnung', () => {
  const one = fetchLines(report({ mismatch: ['a.csv'] }));
  assert.equal(one[0].tone, 'warn');
  assert.match(one[0].text, /1 Ladedatei/);
  assert.ok(!one.some(l => l.tone === 'ok'));
  assert.ok(!one.some(l => l.text.includes('Keine neuen Ladevorgänge geholt.')));
  const two = fetchLines(report({ mismatch: ['a.csv', 'b.csv'] }));
  assert.match(two[0].text, /2 Ladedateien/);
  assert.match(two[0].text, /a\.csv, b\.csv/);
  // Anderes wurde trotzdem geholt: die Meldung dazu bleibt, die Warnung kommt dazu.
  const f = [{ name: 'c.csv', text: 'x', final_copy: true }];
  const mixed = fetchLines(report({ fetched: f, mismatch: ['a.csv'] }));
  assert.deepEqual(mixed.map(l => l.tone), ['ok', 'warn']);
  assert.equal(mixed[0].text, '1 Ladevorgang geholt.');
});

test('Fuenf schwaechste Zellen und Temperaturen', () => {
  assert.deepEqual(weakTable(session()).map(r => r.cell), ['63', '62', '75', '42', '47']);
  assert.equal(weakTable(session())[0].dev, `-43${NB}mV`);
  assert.deepEqual(weakTable(session({ weakest: [] })), []);
  const t = temperatureRows(session());
  assert.deepEqual(t.map(r => r.label), ['Akku', 'Ladegerät', 'Ladesteckdose']);
  assert.deepEqual(t.map(r => r.value), [`24,5${NB}°C`, `40,0${NB}°C`, 'kein Wert']);
});

test('Verlauf bei 80 %: die drei Zellen mit der tiefsten mittleren Abweichung', () => {
  const trend = [
    { start: 100, soc: 80, dev_mv: [0, -5, -40, -1, -20] },
    { start: 200, soc: 79, dev_mv: [1, -7, -50, -2, -30] },
  ];
  const lines = trendLines(trend);
  assert.deepEqual(lines.map(l => l.cell), [3, 5, 2]);
  assert.deepEqual(lines[0].values, [-40, -50]);
  assert.deepEqual(trendLines([]), []);
});

test('Feste Texte', () => {
  assert.equal(CHARGE_FOOTER, 'Gemessen am Akku. Netzseite und Wirkungsgrad liefert das OVMS bei diesem Fahrzeug nicht.');
  assert.equal(NO_CELLS_HINT, 'Keine Zellwerte: Das Batteriesteuergerät hat beim Laden nicht geantwortet.');
  assert.match(EMPTY_TEXT, /Noch keine Ladevorgänge/);
});

test('Textwaechter: keine Gedankenstriche, nie ein Wirkungsgrad mit Zahl', () => {
  for (const rel of ['./charge.ts', './components/ChargeCard.svelte']) {
    const src = readFileSync(new URL(rel, import.meta.url), 'utf8');
    assert.doesNotMatch(src, /[–—]/, rel);
    assert.doesNotMatch(src, /Wirkungsgrad:\s*[\d{$]/, rel);
  }
});
