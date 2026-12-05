// Tests fuer das eigene Auto (Einstellungen, Abschnitt "Dein smart"): Farbauswahl,
// Voreinstellung, Pruefung der gespeicherten Datei und der freie Farbwaehler.
// Laufen mit: npm test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  DEFAULT_VEHICLE, TRIDION_PAINTS, BODY_PAINTS, ROOF, normalizeVehicle, paintName, carColors,
  isHexColor, hexToHsl, hslToHex,
} from './vehicle.ts';

const here = new URL('./', import.meta.url);

test('Voreinstellung ist Mareks Auto: Tridion Silber, Karosserie Schwarz, Cabrio', () => {
  assert.equal(paintName(TRIDION_PAINTS, DEFAULT_VEHICLE.tridion), 'Silber');
  assert.equal(paintName(BODY_PAINTS, DEFAULT_VEHICLE.body), 'Schwarz');
  assert.equal(DEFAULT_VEHICLE.cabrio, true);
});

test('Tridion in Schwarz, Silber oder Weiß', () => {
  assert.deepEqual(TRIDION_PAINTS.map(p => p.name), ['Schwarz', 'Silber', 'Weiß']);
});

test('Karosserie in den typischen 451-Farben', () => {
  assert.deepEqual(BODY_PAINTS.map(p => p.name),
    ['Schwarz', 'Weiß', 'Silber', 'Rot', 'Blau', 'Gelb', 'Grün', 'Orange', 'Grau matt']);
});

test('Jede Vorgabefarbe ist gueltig und je Liste nur einmal vergeben', () => {
  for (const list of [TRIDION_PAINTS, BODY_PAINTS]) {
    for (const p of list) assert.ok(isHexColor(p.hex) && p.hex === p.hex.toLowerCase(), p.hex);
    assert.equal(new Set(list.map(p => p.hex)).size, list.length);
  }
});

test('Farbnamen nur fuer Vorgabefarben, sonst frei (null)', () => {
  assert.equal(paintName(BODY_PAINTS, '#C8102E'), 'Rot');
  assert.equal(paintName(BODY_PAINTS, '#123456'), null);
  assert.equal(paintName(TRIDION_PAINTS, '#c8102e'), null);
});

test('Nur #rrggbb gilt als Farbe', () => {
  for (const ok of ['#000000', '#c8102e', '#ABCDEF']) assert.equal(isHexColor(ok), true, ok);
  for (const bad of ['', 'red', '#fff', '#12345g', '#1234567', 'url(#b)', null, 5]) {
    assert.equal(isHexColor(bad), false, String(bad));
  }
});

test('Gespeichertes Auto wird uebernommen, Farben klein geschrieben', () => {
  assert.deepEqual(normalizeVehicle({ tridion: '#2B2B2E', body: '#C8102E', cabrio: false }),
    { tridion: '#2b2b2e', body: '#c8102e', cabrio: false });
});

test('Unbrauchbares gespeichertes Auto ergibt die Voreinstellung', () => {
  for (const bad of [null, undefined, 'x', {}, { tridion: '#b9bec5', body: 'rot', cabrio: true },
    { tridion: '#b9bec5', body: '#c8102e' }, { tridion: '#b9bec5', body: '#c8102e', cabrio: 'ja' }]) {
    assert.deepEqual(normalizeVehicle(bad), DEFAULT_VEHICLE, JSON.stringify(bad));
  }
});

test('Cabrio mit dunkelgrauem Stoffverdeck, Coupe mit dunkel getoentem Glasdach', () => {
  const cab = carColors({ tridion: '#b9bec5', body: '#16171a', cabrio: true });
  const coupe = carColors({ tridion: '#2b2b2e', body: '#c8102e', cabrio: false });
  assert.deepEqual(cab, { body: '#16171a', tridion: '#b9bec5', roof: ROOF.cabrio });
  assert.deepEqual(coupe, { body: '#c8102e', tridion: '#2b2b2e', roof: ROOF.coupe });
  assert.notEqual(ROOF.cabrio, ROOF.coupe);
});

test('Farbwaehler: bekannte Werte von Hex nach HSL und zurueck', () => {
  assert.deepEqual(hexToHsl('#ff0000'), { h: 0, s: 100, l: 50 });
  assert.deepEqual(hexToHsl('#ffffff'), { h: 0, s: 0, l: 100 });
  assert.equal(hslToHex(0, 100, 50), '#ff0000');
  assert.equal(hslToHex(120, 100, 25), '#008000');
  assert.equal(hslToHex(240, 100, 50), '#0000ff');
  assert.equal(hslToHex(0, 0, 0), '#000000');
});

test('Farbwaehler verliert keine Vorgabefarbe', () => {
  for (const p of [...TRIDION_PAINTS, ...BODY_PAINTS]) {
    const { h, s, l } = hexToHsl(p.hex);
    assert.equal(hslToHex(h, s, l), p.hex, p.name);
  }
});

test('Farbwaehler: Farbton laeuft rund, Saettigung und Helligkeit werden geklemmt', () => {
  assert.equal(hslToHex(360, 100, 50), '#ff0000');
  assert.equal(hslToHex(-120, 150, 50), '#0000ff');
  assert.equal(hslToHex(0, 0, 130), '#ffffff');
});

// Voreinstellung an drei Stellen: hier, im Backend (unlesbare Datei) und in theme.css (Farbe,
// solange nichts geladen ist). Alle drei muessen gleich sein.
test('Voreinstellung im Backend ist dieselbe', () => {
  const rs = readFileSync(new URL('../../src-tauri/src/config.rs', here), 'utf8');
  const block = rs.match(/impl Default for VehicleCfg \{[\s\S]*?\n\}/)?.[0] ?? '';
  assert.match(block, new RegExp(`tridion: "${DEFAULT_VEHICLE.tridion}"`), block);
  assert.match(block, new RegExp(`body: "${DEFAULT_VEHICLE.body}"`), block);
  assert.match(block, new RegExp(`cabrio: ${DEFAULT_VEHICLE.cabrio}`), block);
});

test('Voreinstellung in theme.css ist dieselbe', () => {
  const css = readFileSync(new URL('theme.css', here), 'utf8');
  const token = name => css.match(new RegExp(`${name}:\\s*(#[0-9a-f]{6})`))?.[1];
  const c = carColors(DEFAULT_VEHICLE);
  assert.equal(token('--car-body'), c.body);
  assert.equal(token('--car-tridion'), c.tridion);
  assert.equal(token('--car-roof'), c.roof);
});
