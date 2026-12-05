// Tests fuer die Ladeanzeige (Busy.svelte): Sekundenzaehler und Text je OVMS-Abfrage.
// Laufen ohne Zusatzpakete mit dem Node-Testlauf: npm test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { formatElapsed, busyText } from './busy.ts';

// Geschuetztes Leerzeichen: Zahl und Einheit brechen nicht um.
const NB = String.fromCharCode(0xa0);

test('Zaehler unter einer Minute in ganzen Sekunden, abgerundet', () => {
  assert.equal(formatElapsed(0), `0${NB}s`);
  assert.equal(formatElapsed(999), `0${NB}s`);
  assert.equal(formatElapsed(1000), `1${NB}s`);
  assert.equal(formatElapsed(23_900), `23${NB}s`);
  assert.equal(formatElapsed(59_999), `59${NB}s`);
});

test('Zaehler ab einer Minute als Minuten und zweistellige Sekunden', () => {
  assert.equal(formatElapsed(60_000), `1:00${NB}min`);
  assert.equal(formatElapsed(65_000), `1:05${NB}min`);
  assert.equal(formatElapsed(83_400), `1:23${NB}min`);
  assert.equal(formatElapsed(10 * 60_000 + 7_000), `10:07${NB}min`);
});

test('Zaehler ohne sinnvolle Zeit bleibt bei 0 s', () => {
  // Uhr zurueckgestellt oder Startzeit noch nicht gesetzt: nie "-1 s" oder "NaN s".
  assert.equal(formatElapsed(-1500), `0${NB}s`);
  assert.equal(formatElapsed(Number.NaN), `0${NB}s`);
});

const IDLE = {
  reading: false, clearingAll: false, clearingOne: false, times: false, tyres: false,
  cells: false, charge: false, status: false, connecting: false,
};

test('Ohne laufende Abfrage kein Text (keine Ladeanzeige)', () => {
  assert.equal(busyText(IDLE), null);
});

test('Jede OVMS-Abfrage hat ihren eigenen Text', () => {
  assert.equal(busyText({ ...IDLE, reading: true }), 'Lese Steuergeräte …');
  assert.equal(busyText({ ...IDLE, times: true }), 'Lese Zeitangaben …');
  assert.equal(busyText({ ...IDLE, clearingOne: true }), 'Lösche Fehlerspeicher …');
  assert.equal(busyText({ ...IDLE, clearingAll: true }), 'Lösche alle Fehlerspeicher …');
  assert.equal(busyText({ ...IDLE, tyres: true }), 'Lese Reifendruck …');
  assert.equal(busyText({ ...IDLE, cells: true }), 'Lese Zellwerte …');
  assert.equal(busyText({ ...IDLE, charge: true }), 'Hole Ladevorgänge …');
  assert.equal(busyText({ ...IDLE, status: true }), 'Lese Fahrzeugstatus …');
  assert.equal(busyText({ ...IDLE, connecting: true }), 'Prüfe Verbindung …');
});

test('Jeder Schalter allein ergibt eine Ladeanzeige', () => {
  // Die Seite sperrt die Knoepfe genau dann, wenn busyText nicht null ist. Also muss jeder
  // Schalter allein einen Text liefern, sonst waeren die Knoepfe ohne sichtbaren Grund gesperrt.
  for (const key of Object.keys(IDLE)) {
    assert.notEqual(busyText({ ...IDLE, [key]: true }), null, key);
  }
});
