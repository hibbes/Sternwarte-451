// Tests fuer die smart-Zeichnung der Ladeanzeige und der Vorschau (SmartCar.svelte): Sie
// ist genau die Seitenansicht aus app/design/gen_smart451.py (nach Mareks eigenem Foto), und
// ihre Farben kommen nur ueber CSS-Variablen. Laufen mit: npm test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { SMART451 } from './smart451.ts';
import { DEFAULT_VEHICLE, TRIDION_PAINTS, BODY_PAINTS, ROOF, carColors } from './vehicle.ts';

const here = new URL('./', import.meta.url);
const design = new URL('../../design/', here);
const gen = readFileSync(new URL('gen_smart451.py', design), 'utf8');

const FILES = ['smart451-marek.svg', 'smart451-rot.svg', 'smart451-weiss.svg'];
const svgOf = (file) => readFileSync(new URL(file, design), 'utf8');

test('Die Farbfassungen zeigen genau die Geometrie aus smart451.ts', () => {
  const S = SMART451;
  for (const file of FILES) {
    const svg = svgOf(file);
    for (const name of ['BODY', 'WELLS', 'ROOF_EDGE', 'RAIL', 'PILLAR', 'WINDOW', 'REARWIN', 'CORNER',
      'SEAL', 'STRUT', 'DOOR']) {
      assert.ok(svg.includes(`<path d="${S[name]}"`), `${file}: ${name}`);
    }
    const [hx, hy] = S.HEAD;
    const [rx, ry, rot] = S.HEAD_SHAPE;
    assert.ok(svg.includes(`<ellipse cx="${hx}" cy="${hy}" rx="${rx}" ry="${ry}" transform="rotate(${rot} ${hx} ${hy})"`),
      `${file}: Scheinwerfer`);
    assert.ok(svg.includes(`<ellipse cx="${S.MIRROR[0]}" cy="${S.MIRROR[1]}"`), `${file}: Spiegel`);
    for (const [x, y] of S.TAILS) assert.ok(svg.includes(`<ellipse cx="${x}" cy="${y}"`), `${file}: Ruecklicht`);
    for (const cx of S.WHEELS) assert.ok(svg.includes(`translate(${cx} ${S.WHEEL_Y})`), `${file}: Rad ${cx}`);
    assert.ok(svg.includes(`viewBox="${S.VIEWBOX}"`), `${file}: Ausschnitt`);
    assert.ok(svg.includes(`<rect x="128" y="${S.ROAD_Y}"`), `${file}: Strasse`);
  }
});

test('Raeder bei x 177 und 373 auf y 331,2, Ausschnitt und Strasse wie bisher', () => {
  // Der Rahmen der Ladeanzeige (SmartCar.svelte, fahrende Szene) haengt an diesen Werten.
  assert.deepEqual(SMART451.WHEELS, [177, 373]);
  assert.equal(SMART451.WHEEL_Y, 331.2);
  assert.equal(SMART451.VIEWBOX, '128 184 298 184');
  assert.equal(SMART451.ROAD_Y, 360);
});

test('Die Zeichnung beruht auf dem eigenen Foto, nicht auf einer fremden Vorlage', () => {
  assert.doesNotMatch(gen, /ref_smart|vorlage-marek/);
  assert.match(gen, /foto-eigenes-auto\.jpg/);
  const ignore = readFileSync(new URL('../../../.gitignore', here), 'utf8');
  assert.match(ignore, /^app\/design\/foto-\*$/m, 'Foto nicht gesperrt');
});

test('Die Komponente nimmt alle Koordinaten der Karosserie aus smart451.ts', () => {
  const svelte = readFileSync(new URL('components/SmartCar.svelte', here), 'utf8');
  const shell = svelte.match(/<g class="shell">([\s\S]*?)<\/g>\s*\{#each/)?.[1] ?? '';
  assert.ok(shell.length > 0, 'shell fehlt');
  assert.doesNotMatch(shell, /\sd="M /, 'fester Pfad in der Komponente');
  assert.doesNotMatch(shell, /\s(cx|cy)="\d/, 'feste Mitte in der Komponente');
});

test('Die Zeichnung hat keine festen Farben, nur CSS-Variablen', () => {
  const svelte = readFileSync(new URL('components/SmartCar.svelte', here), 'utf8');
  const markup = svelte.replace(/<style>[\s\S]*<\/style>/, '');
  assert.doesNotMatch(markup, /(fill|stroke)=["{]?#/, 'feste Farbe im Markup');
  const css = svelte.match(/<style>([\s\S]*)<\/style>/)?.[1] ?? '';
  for (const [, prop, value] of css.matchAll(/(fill|stroke|background)\s*:\s*([^;}]+)/g)) {
    assert.match(value.trim(), /^(var\(--[\w-]+\)|none)$/, `${prop}: ${value}`);
  }
  // Die sechs Farben aus den Einstellungen und dem Farbschema.
  for (const token of ['--car-body', '--car-tridion', '--car-roof', '--car-glass', '--car-tyre', '--car-rim']) {
    assert.ok(css.includes(`var(${token})`), `${token} fehlt`);
  }
});

// Die Farbfassungen in app/design (vorschau.html) sind abgenommen. Wer dasselbe Auto in den
// Einstellungen wählt, muss genau sie sehen: Karosserie, Tridion und Dach wie carColors,
// alles andere wie die Tokens in theme.css.
const hex = (paints, name) => paints.find(p => p.name === name).hex;
const FASSUNGEN = [
  ['smart451-marek.svg', DEFAULT_VEHICLE],
  ['smart451-rot.svg', { tridion: hex(TRIDION_PAINTS, 'Schwarz'), body: hex(BODY_PAINTS, 'Rot'), cabrio: true }],
  ['smart451-weiss.svg', { tridion: hex(TRIDION_PAINTS, 'Silber'), body: hex(BODY_PAINTS, 'Weiß'), cabrio: true }],
];

/** Wert eines Tokens aus theme.css. */
function token(name) {
  const theme = readFileSync(new URL('theme.css', here), 'utf8');
  const m = theme.match(new RegExp(`${name}\\s*:\\s*(#[0-9a-f]{6})`));
  assert.ok(m, `${name} fehlt in theme.css`);
  return m[1];
}

/** Farbe (fill oder stroke) jedes Elements, dessen Tag mit `start` beginnt. */
function colorsOf(svg, start, attr) {
  const out = [];
  for (let i = svg.indexOf(start); i >= 0; i = svg.indexOf(start, i + 1)) {
    const tag = svg.slice(i, svg.indexOf('>', i));
    out.push(tag.match(new RegExp(`\\s${attr}="(#[0-9a-f]{6})"`))?.[1] ?? `kein ${attr}`);
  }
  assert.ok(out.length > 0, `${start} fehlt`);
  return out;
}

test('Farbfassungen in app/design zeigen, was die App für dasselbe Auto zeichnet', () => {
  const S = SMART451;
  const tyre = token('--car-tyre');
  for (const [file, vehicle] of FASSUNGEN) {
    const svg = svgOf(file);
    const car = carColors(vehicle);
    const parts = [
      [`<path d="${S.BODY}" fill=`, 'fill', car.body],
      [`<path d="${S.WELLS}"`, 'fill', tyre],
      [`<path d="${S.ROOF_EDGE}"`, 'stroke', car.roof],
      [`<path d="${S.REARWIN}"`, 'fill', car.roof],
      [`<path d="${S.RAIL}"`, 'stroke', car.tridion],
      [`<path d="${S.PILLAR}"`, 'fill', car.tridion],
      [`<path d="${S.WINDOW}"`, 'fill', token('--car-glass')],
      [`<path d="${S.CORNER}"`, 'fill', tyre],
      [`<path d="${S.SEAL}"`, 'stroke', tyre],
      [`<path d="${S.STRUT}"`, 'stroke', tyre],
      [`<path d="${S.DOOR}"`, 'stroke', tyre],
      [`<ellipse cx="${S.MIRROR[0]}"`, 'fill', car.tridion],
      [`<ellipse cx="${S.HEAD[0]}"`, 'fill', token('--car-lamp')],
      [`<ellipse cx="${S.TAILS[0][0]}"`, 'fill', token('--car-tail')],
      ['<circle r="29.5"', 'fill', tyre],
      ['<circle r="21.6"', 'fill', token('--car-rim')],
      ['<g fill=', 'fill', tyre],
      [`<rect x="128" y="${S.ROAD_Y}"`, 'fill', token('--road')],
    ];
    for (const [start, attr, want] of parts) {
      for (const got of colorsOf(svg, start, attr)) assert.equal(got, want, `${file}: ${start.slice(0, 40)}`);
    }
  }
});

test('Der Generator malt jedes Stoffverdeck in der Dachfarbe der App', () => {
  const calls = [...gen.matchAll(/smart451-(marek|rot|weiss)\.svg','w'\)\.write\(svg\('(#\w+)','(#\w+)','(#\w+)'/g)];
  assert.deepEqual(calls.map(c => c[1]), ['marek', 'rot', 'weiss']);
  for (const [, name, , , roof] of calls) assert.equal(roof, ROOF.cabrio, name);
});
