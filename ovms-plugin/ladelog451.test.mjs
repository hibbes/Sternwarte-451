// Tests fuer ovms-plugin/ladelog451.js (laeuft auf dem OVMS unter Duktape, hier unter Node).
// Aufruf: node --test ovms-plugin/
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const require = createRequire(import.meta.url);
const PLUGIN = fileURLToPath(new URL('./ladelog451.js', import.meta.url));
const SOURCE = readFileSync(PLUGIN, 'utf8');

const T0 = 1796466960; // 2026-12-05 10:36:00 UTC, erfunden

/** Laedt das Plugin frisch, mit Attrappen fuer die OVMS-Globals. */
function load({ metrics = () => ({}), save } = {}) {
  const subs = [];
  const saves = [];
  globalThis.PubSub = { subscribe: (ev, fn) => subs.push([ev, fn]) };
  globalThis.OvmsMetrics = { GetValues: (names) => { globalThis.__asked = names; return metrics(); } };
  globalThis.VFS = {
    Save: (cfg) => {
      saves.push(cfg);
      if (save) save(cfg, saves.length);
      else cfg.done && cfg.done();
    },
  };
  delete require.cache[PLUGIN];
  const mod = require(PLUGIN);
  return { mod, subs, saves };
}

/** 93 erfundene Zellspannungen um 3,757 V, Zellen 62, 63 und 93 tief, 23 hoch. */
function cells() {
  const v = Array.from({ length: 93 }, () => 3.757);
  v[61] = 3.723; v[62] = 3.727; v[92] = 3.727; v[22] = 3.772;
  return v;
}

function metricsAt({ charging = true, pilot = true, soc = 41, state = 'charging' } = {}) {
  return {
    'v.c.charging': charging,
    'v.c.pilot': pilot,
    'v.c.state': state,
    'v.c.type': 'type2',
    'v.c.mode': 'standard',
    'v.c.kwh': 1.62233,
    'v.b.soc': soc,
    'xse.v.b.real.soc': 47.5,
    'v.b.voltage': 351.8,
    'v.b.current': 6,
    'v.b.power': -2.1108,
    'v.b.12v.voltage': 15.15,
    'v.b.c.voltage': cells(),
    'v.b.c.temp': [8.64, 9.1, 9.5, 10, 10.5, 11, 11.5, 12, 12.2344],
    'xse.v.nlg6.temp.coolingplate': 5,
    'xse.v.nlg6.temp.socket': 7,
    'xse.v.nlg6.dc.hv': 351.1,
    'xse.v.nlg6.amps.setpoint': 12,
  };
}

// --- reine Logik -------------------------------------------------------------------------

test('cellStats: Minimum, Maximum, Zellnummern, Mittel und Streuung in mV', () => {
  const { mod } = load();
  const s = mod.cellStats(cells());
  assert.equal(s.min, 3723);
  assert.equal(s.minCell, 62);
  assert.equal(s.max, 3772);
  assert.equal(s.maxCell, 23);
  assert.equal(s.mean, 3756); // (89 x 3757 + 3723 + 3727 + 3727 + 3772) / 93 = 3756,15
  assert.ok(s.sd > 0 && s.sd < 10, `Streuung ${s.sd}`);
  assert.equal(Math.round(s.sd * 10) / 10, s.sd);
});

test('cellStats: leeres oder kaputtes Feld ergibt null', () => {
  const { mod } = load();
  assert.equal(mod.cellStats([]), null);
  assert.equal(mod.cellStats(undefined), null);
  assert.equal(mod.cellStats([3.7, 'x', 3.8]), null);
});

test('fileName: UTC-Startzeit als JJJJMMTT-HHMM.csv', () => {
  const { mod } = load();
  assert.equal(mod.fileName(new Date(Date.UTC(2026, 11, 5, 10, 36, 59))), '20261205-1036.csv');
  assert.equal(mod.fileName(new Date(Date.UTC(2027, 0, 9, 3, 4))), '20270109-0304.csv');
});

test('lineK: Formatversion, Plugin-Version, Ladeart, Modus, Sollstrom', () => {
  const { mod } = load();
  const f = mod.lineK(metricsAt(), '1.0').split(',');
  assert.deepEqual(f, ['K', '1', '1.0', 'type2', 'standard', '12']);
});

test('lineM: 21 Felder in fester Reihenfolge', () => {
  const { mod } = load();
  const f = mod.lineM(T0, metricsAt()).split(',');
  assert.equal(f.length, 21);
  assert.deepEqual(f, ['M', String(T0), '41', '47.5', '351.8', '6', '-2.11', '1.62', '3723', '3772',
    '3756', f[11], '62', '23', '8.6', '12.2', '5', '7', '351.1', '15.15', 'charging']);
});

test('lineM: fehlende Metrik ergibt leeres Feld an ihrer Stelle', () => {
  const { mod } = load();
  const m = metricsAt();
  delete m['xse.v.b.real.soc'];
  m['xse.v.nlg6.temp.socket'] = '';
  m['v.b.c.voltage'] = [];
  const f = mod.lineM(T0, m).split(',');
  assert.equal(f.length, 21);
  assert.equal(f[3], '');
  assert.equal(f[17], '');
  assert.deepEqual(f.slice(8, 14), ['', '', '', '', '', '']);
});

test('lineK und lineM: Kommas und Zeilenumbrueche aus Texten entfernt', () => {
  const { mod } = load();
  const m = metricsAt({ state: 'char,ging\nX' });
  m['v.c.type'] = 'type2\r';
  assert.equal(mod.lineM(T0, m).split(',').length, 21);
  assert.ok(!mod.lineM(T0, m).includes('\n'));
  assert.equal(mod.lineK(m, '1.0').split(',').length, 6);
});

test('lineZ: Zeit, 93 Zellen in mV, 9 Temperaturen in 0,1 Grad', () => {
  const { mod } = load();
  const f = mod.lineZ(T0, metricsAt()).split(',');
  assert.equal(f.length, 2 + 93 + 9);
  assert.equal(f[0], 'Z');
  assert.equal(f[1], String(T0));
  assert.equal(f[2 + 61], '3723');
  assert.equal(f[2 + 93], '86');
  assert.equal(f[2 + 93 + 8], '122');
});

test('lineZ: ohne Zellspannungen keine Zeile, ohne Temperaturen neun leere Felder', () => {
  const { mod } = load();
  const m = metricsAt();
  m['v.b.c.temp'] = undefined;
  const f = mod.lineZ(T0, m).split(',');
  assert.equal(f.length, 104);
  assert.deepEqual(f.slice(95), Array(9).fill(''));
  m['v.b.c.voltage'] = [];
  assert.equal(mod.lineZ(T0, m), null);
});

test('lineL und lineE', () => {
  const { mod } = load();
  assert.equal(mod.lineL(T0, 7), `L,${T0},7`);
  assert.equal(mod.lineE(T0, 'done', 'pilot_off'), `E,${T0},done,pilot_off`);
});

// --- Zustandsmaschine --------------------------------------------------------------------

const kinds = (lines) => lines.map((l) => l[0]).join('');

test('step: ohne Laden passiert nichts', () => {
  const { mod } = load();
  const r = mod.step(null, metricsAt({ charging: false }), T0);
  assert.equal(r.state, null);
  assert.equal(r.lines.length, 0);
  assert.equal(r.flush, false);
});

test('step: Ladebeginn legt Datei an und schreibt K, M, Z', () => {
  const { mod } = load();
  const r = mod.step(null, metricsAt(), T0);
  assert.equal(r.state.file, '20261205-1036.csv');
  assert.equal(r.file, '20261205-1036.csv');
  assert.equal(kinds(r.lines), 'KMZ');
  assert.equal(r.flush, false);
  assert.equal(r.close, false);
});

test('step: Schalter als Text (yes/no) wirken wie true/false', () => {
  const { mod } = load();
  const m = metricsAt();
  m['v.c.charging'] = 'yes';
  m['v.c.pilot'] = 'yes';
  let r = mod.step(null, m, T0);
  assert.equal(kinds(r.lines), 'KMZ');
  const off = metricsAt({ state: 'stopped' });
  off['v.c.charging'] = 'no';
  off['v.c.pilot'] = 'no';
  r = mod.step(r.state, off, T0 + 60);
  assert.equal(r.close, true);
  assert.match(r.lines[1], /pilot_off$/);
});

test('step: unbekannter Pilotzustand beendet nicht sofort', () => {
  const { mod } = load();
  let r = mod.step(null, metricsAt(), T0);
  const m = metricsAt({ charging: false });
  delete m['v.c.pilot'];
  r = mod.step(r.state, m, T0 + 60);
  assert.equal(r.close, false);
});

test('step: ohne gestellte Uhr (vor 2020) beginnt kein Ladevorgang', () => {
  const { mod } = load();
  const r = mod.step(null, metricsAt(), 1000);
  assert.equal(r.state, null);
  assert.equal(r.lines.length, 0);
});

test('step: Folgeminute nur M, Z nach 600 s, ab 90 % jede Minute Z', () => {
  const { mod } = load();
  let s = mod.step(null, metricsAt(), T0).state;
  let r = mod.step(s, metricsAt(), T0 + 60);
  assert.equal(kinds(r.lines), 'M');
  r = mod.step(r.state, metricsAt(), T0 + 600);
  assert.equal(kinds(r.lines), 'MZ');
  r = mod.step(r.state, metricsAt({ soc: 90 }), T0 + 660);
  assert.equal(kinds(r.lines), 'MZ');
});

test('step: Schreiben alle 600 s', () => {
  const { mod } = load();
  let r = mod.step(null, metricsAt(), T0);
  r = mod.step(r.state, metricsAt(), T0 + 540);
  assert.equal(r.flush, false);
  r = mod.step(r.state, metricsAt(), T0 + 600);
  assert.equal(r.flush, true);
  r = mod.step(r.state, metricsAt(), T0 + 660);
  assert.equal(r.flush, false);
  r = mod.step(r.state, metricsAt(), T0 + 1200);
  assert.equal(r.flush, true);
});

test('step: Ende nach zwei Minuten ohne Laden, mit Z und E', () => {
  const { mod } = load();
  let r = mod.step(null, metricsAt(), T0);
  r = mod.step(r.state, metricsAt({ charging: false, state: 'done' }), T0 + 60);
  assert.equal(r.lines.length, 0);
  assert.equal(r.close, false);
  assert.ok(r.state);
  r = mod.step(r.state, metricsAt({ charging: false, state: 'done' }), T0 + 120);
  assert.equal(kinds(r.lines), 'ZE');
  assert.equal(r.lines[1], `E,${T0 + 120},done,charging_no`);
  assert.equal(r.close, true);
  assert.equal(r.flush, true);
  assert.equal(r.state, null);
  assert.equal(r.file, '20261205-1036.csv');
});

test('step: eine Minute ohne Laden zaehlt nicht, wenn danach wieder geladen wird', () => {
  const { mod } = load();
  let r = mod.step(null, metricsAt(), T0);
  r = mod.step(r.state, metricsAt({ charging: false }), T0 + 60);
  r = mod.step(r.state, metricsAt(), T0 + 120);
  r = mod.step(r.state, metricsAt({ charging: false }), T0 + 180);
  assert.equal(r.close, false);
});

test('step: Stecker gezogen beendet sofort mit pilot_off', () => {
  const { mod } = load();
  let r = mod.step(null, metricsAt(), T0);
  r = mod.step(r.state, metricsAt({ charging: false, pilot: false, state: 'stopped' }), T0 + 60);
  assert.equal(kinds(r.lines), 'ZE');
  assert.equal(r.lines[1], `E,${T0 + 60},stopped,pilot_off`);
  assert.equal(r.close, true);
});

test('step: veraendert den alten Zustand nicht', () => {
  const { mod } = load();
  const s = mod.step(null, metricsAt(), T0).state;
  const copy = JSON.stringify(s);
  mod.step(s, metricsAt(), T0 + 600);
  assert.equal(JSON.stringify(s), copy);
});

// --- Puffer ------------------------------------------------------------------------------

test('capBuffer: verwirft zuerst die aeltesten Z, dann M; K, L und E bleiben', () => {
  const { mod } = load();
  const z = 'Z,' + 'x'.repeat(98);
  const m = 'M,' + 'y'.repeat(48);
  const lines = ['K,1', m, z, m, z, m, 'L,1,2', 'E,1,done,pilot_off'];
  const r = mod.capBuffer(lines, 200);
  assert.ok(r.lines.join('\n').length + 1 <= 200);
  assert.ok(r.lines.includes('K,1'));
  assert.ok(r.lines.includes('L,1,2'));
  assert.ok(r.lines.includes('E,1,done,pilot_off'));
  assert.ok(!r.lines.some((l) => l[0] === 'Z'));
  assert.equal(r.dropped, lines.length - r.lines.length);
  assert.deepEqual(mod.capBuffer(['K,1'], 200), { lines: ['K,1'], dropped: 0 });
});

// --- Anbindung ans OVMS ------------------------------------------------------------------

test('Laden des Plugins abonniert ticker.60 und sonst nichts', () => {
  const { subs } = load();
  assert.deepEqual(subs.map((s) => s[0]), ['ticker.60']);
});

test('tick: fragt die Metriken einmal mit fester Namensliste ab', () => {
  const { mod } = load({ metrics: () => metricsAt({ charging: false }) });
  globalThis.__asked = null;
  mod.tick(T0);
  assert.deepEqual(globalThis.__asked, mod.METRICS);
  assert.ok(!mod.METRICS.some((n) => /vin|mybms|odometer|pos\./.test(n)));
});

test('tick: schreibt erst nach 600 s, dann alles angehaengt in die Ladedatei', () => {
  const { mod, saves } = load({ metrics: () => metricsAt() });
  for (let i = 0; i < 10; i++) mod.tick(T0 + 60 * i);
  assert.equal(saves.length, 0);
  mod.tick(T0 + 600);
  assert.equal(saves.length, 1);
  assert.equal(saves[0].path, '/sd/usr/sternwarte/ladung/20261205-1036.csv');
  assert.equal(saves[0].append, true);
  assert.equal(kinds(saves[0].data.trim().split('\n')), 'KMZ' + 'M'.repeat(9) + 'MZ');
  assert.ok(saves[0].data.endsWith('\n'));
});

test('tick: am Ende wird sofort geschrieben, danach kein Ladevorgang mehr', () => {
  let charging = true;
  const { mod, saves } = load({ metrics: () => metricsAt({ charging, pilot: charging }) });
  mod.tick(T0);
  charging = false;
  mod.tick(T0 + 60);
  assert.equal(saves.length, 1);
  assert.equal(kinds(saves[0].data.trim().split('\n')), 'KMZZE');
  assert.equal(mod.state().session, null);
  mod.tick(T0 + 120);
  assert.equal(saves.length, 1);
});

test('tick: SD-Karte fehlt, Zeilen bleiben, L-Zeile markiert verworfene', () => {
  let fail = true;
  const { mod, saves } = load({
    metrics: () => metricsAt(),
    save: (cfg) => (fail ? cfg.fail('volume not mounted') : cfg.done()),
  });
  for (let i = 0; i <= 10; i++) mod.tick(T0 + 60 * i);
  assert.equal(saves.length, 1);
  assert.equal(mod.state().lastError, 'volume not mounted');
  assert.ok(mod.state().pendingLines > 0);
  fail = false;
  for (let i = 11; i <= 20; i++) mod.tick(T0 + 60 * i);
  assert.equal(saves.length, 2);
  const lines = saves[1].data.trim().split('\n');
  assert.equal(lines[0][0], 'K');
  assert.equal(mod.state().pendingLines, 0);
});

test('tick: ueberlaufender Puffer bei fehlender Karte setzt eine L-Zeile an den Anfang', () => {
  let fail = true;
  const { mod, saves } = load({
    metrics: () => metricsAt({ soc: 95 }),
    save: (cfg) => (fail ? cfg.fail('volume not mounted') : cfg.done()),
  });
  // ab 95 % jede Minute eine Z-Zeile (rund 470 Byte): nach 3 Stunden ueber 64 KB
  for (let i = 0; i <= 180; i++) mod.tick(T0 + 60 * i);
  assert.ok(mod.state().pendingBytes <= 65536, `Puffer ${mod.state().pendingBytes}`);
  fail = false;
  mod.tick(T0 + 60 * 190);
  const last = saves[saves.length - 1].data.trim().split('\n');
  assert.equal(last[0][0], 'L');
  assert.ok(Number(last[0].split(',')[2]) > 0);
});

test('tick: zwei Schreibvorgaenge laufen nie gleichzeitig', () => {
  const pending = [];
  let charging = true;
  const { mod, saves } = load({
    metrics: () => metricsAt({ charging, pilot: charging }),
    save: (cfg) => pending.push(cfg),
  });
  for (let i = 0; i <= 10; i++) mod.tick(T0 + 60 * i);
  assert.equal(saves.length, 1);
  charging = false;
  mod.tick(T0 + 660); // Ende: will schreiben, erster Schreibvorgang laeuft noch
  assert.equal(saves.length, 1);
  pending[0].done();
  assert.equal(saves.length, 2);
  assert.equal(saves[1].data.trim().split('\n').pop()[0], 'E');
});

// Am 05.12.2026 beim Laden ohne Zuendung: Zellen, Fuehler und Ladegeraet veraltet (Poller
// bekam keine Antwort), Werte vom Bus frisch. Veraltetes darf nicht als Messung erscheinen.
const STALE_WHILE_CHARGING = ['v.b.c.voltage', 'v.b.c.temp', 'xse.v.nlg6.temp.coolingplate',
  'xse.v.nlg6.temp.socket', 'xse.v.nlg6.dc.hv', 'xse.v.nlg6.amps.setpoint'];

test('fresh: veraltete Messwerte fallen weg, Schalter und Zustand bleiben', () => {
  const { mod } = load();
  const stale = new Set([...STALE_WHILE_CHARGING, 'v.c.charging', 'v.c.pilot', 'v.c.state']);
  const m = mod.fresh(metricsAt(), (n) => stale.has(n));
  for (const n of STALE_WHILE_CHARGING) assert.equal(m[n], undefined, n);
  assert.equal(m['v.c.charging'], true);
  assert.equal(m['v.c.pilot'], true);
  assert.equal(m['v.c.state'], 'charging');
  assert.equal(m['v.b.soc'], 41);
});

test('tick: veraltete Zellwerte ergeben leere Felder und keine Z-Zeile', () => {
  const { mod, saves } = load({ metrics: () => metricsAt() });
  globalThis.OvmsMetrics.IsStale = (n) => STALE_WHILE_CHARGING.includes(n);
  for (let i = 0; i <= 10; i++) mod.tick(T0 + 60 * i);
  const lines = saves[0].data.trim().split('\n');
  assert.equal(kinds(lines), 'K' + 'M'.repeat(11));
  assert.match(lines[0], /^K,1,[0-9.]+,type2,standard,$/);
  const f = lines[1].split(',');
  assert.equal(f[2], '41');
  assert.deepEqual(f.slice(8, 18), Array(10).fill(''));
  assert.equal(f[18], '');
});

test('tick: ohne IsStale (aeltere Firmware) gelten alle Werte als frisch', () => {
  const { mod, saves } = load({ metrics: () => metricsAt() });
  delete globalThis.OvmsMetrics.IsStale;
  for (let i = 0; i <= 10; i++) mod.tick(T0 + 60 * i);
  assert.equal(kinds(saves[0].data.trim().split('\n')).slice(0, 3), 'KMZ');
});

test('tick: Fehler beim Lesen der Metriken bricht nicht ab', () => {
  const { mod } = load({ metrics: () => { throw new Error('kaputt'); } });
  assert.doesNotThrow(() => mod.tick(T0));
  assert.match(mod.state().lastError, /kaputt/);
});

test('status: kurzer Text fuer den Web-Editor', () => {
  const { mod } = load({ metrics: () => metricsAt() });
  mod.tick(T0);
  assert.match(mod.status(), /20261205-1036\.csv/);
});

// --- Waechter ----------------------------------------------------------------------------

test('Quelltext ist ES5 (Duktape): keine Pfeile, Template-Strings, let, const, class', () => {
  const code = SOURCE.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '');
  assert.ok(!code.includes('=>'), 'Pfeilfunktion');
  assert.ok(!code.includes('`'), 'Template-String');
  assert.ok(!/\blet\b/.test(code), 'let');
  assert.ok(!/\bconst\b/.test(code), 'const');
  assert.ok(!/\bclass\b/.test(code), 'class');
});

test('Quelltext laesst sich als ECMAScript 5 parsen (acorn aus app/node_modules)', async (t) => {
  let acorn;
  try {
    acorn = require('../app/node_modules/acorn');
  } catch {
    t.skip('acorn nicht installiert (npm ci in app/)');
    return;
  }
  assert.doesNotThrow(() => acorn.parse(SOURCE, { ecmaVersion: 5, sourceType: 'script' }));
});

test('Quelltext liest nur: kein Exec, kein metrics set, kein CAN, keine Benachrichtigung, kein Loeschen', () => {
  for (const bad of ['OvmsCommand', 'metrics set', 'can can', 'OvmsNotify', 'vfs rm', 'VFS.Load']) {
    assert.ok(!SOURCE.includes(bad), bad);
  }
});

test('Quelltext ohne Gedankenstriche', () => {
  assert.ok(!/[\u2013\u2014]/.test(SOURCE));
});

// --- Testdateien der App aus dem Code-Pfad des Plugins ------------------------------------
// Die Ladedateien unter app/core/testdata/charge_*.csv entstehen hier aus step(), den
// Zeilenbauern und capBuffer() mit erfundenen Werten. Dieser Test baut sie neu und vergleicht
// mit den eingecheckten Dateien, damit App-Parser und Plugin-Format nicht auseinanderlaufen.
// Neu schreiben nach einer Formatänderung: UPDATE_FIXTURES=1 node --test ovms-plugin/
import { writeFileSync, existsSync } from 'node:fs';

const FIXTURE_DIR = fileURLToPath(new URL('../app/core/testdata/', import.meta.url));

/** Erfundene Messwerte einer Minute: soc steigt, drei Zellen liegen tief, Zahlen aus einem festen Zähler. */
function fixtureBuilder() {
  const { mod } = load();
  let seed = 7;
  const noise = (amp) => { seed = (seed * 1103515245 + 12345) % 2147483648; return ((seed >> 8) % (2 * amp + 1)) - amp; };
  const metrics = (i, { soc0, real0, kwh0, volt, amp, kw, v12, charging = true, pilot = true, state = 'charging', cells: withCells = true }) => {
    const soc = soc0 + 0.5 * i;
    const m = {
      'v.c.charging': charging, 'v.c.pilot': pilot, 'v.c.state': state, 'v.c.type': 'type2', 'v.c.mode': 'standard',
      'v.c.kwh': kwh0 + 0.04 * i, 'v.b.soc': soc, 'xse.v.b.real.soc': real0 + 0.5 * i,
      'v.b.voltage': volt, 'v.b.current': amp, 'v.b.power': kw, 'v.b.12v.voltage': v12,
      'xse.v.nlg6.amps.setpoint': 12,
    };
    if (withCells) {
      const base = 3.4 + (soc - 30) * 0.004;
      const v = Array.from({ length: 93 }, () => base + noise(3) / 1000);
      v[61] -= 0.045; v[62] -= 0.04; v[92] -= 0.038;
      m['v.b.c.voltage'] = v;
      m['v.b.c.temp'] = [8.64, 9.1, 9.5, 10, 10.5, 11, 11.5, 12, 12.2344];
      m['xse.v.nlg6.temp.coolingplate'] = 5; m['xse.v.nlg6.temp.socket'] = 7; m['xse.v.nlg6.dc.hv'] = 351.1;
    }
    return m;
  };
  /** Läuft step() über (t, Metriken)-Paare, wie tick() jede Minute; stale = Namen veralteter Metriken. */
  const run = (ticks, stale = []) => {
    const lines = [];
    let st = null;
    for (const [t, m] of ticks) {
      const r = mod.step(st, mod.fresh(m, (n) => stale.includes(n)), t);
      lines.push(...r.lines);
      st = r.state;
    }
    return lines;
  };
  return { mod, metrics, run };
}

function buildFixtures() {
  const { mod, metrics, run } = fixtureBuilder();
  const live = { soc0: 30, real0: 36.5, kwh0: 0, volt: 351.8, amp: 6, kw: -2.11, v12: 15.15 };
  const sess = (t0, n, o = {}) => Array.from({ length: n }, (_, i) => [t0 + 60 * i, metrics(i, { ...live, ...o })]);
  const off = (t, o = {}) => [[t, metrics(0, { ...live, ...o, charging: false, state: 'done' })]];
  const text = (lines) => lines.join('\n') + '\n';

  // Vollständig: 2 Stunden, Z alle 10 Minuten, zwei Zeitpunkte ohne Ladung beenden den Vorgang.
  const t0 = 1796470000;
  const complete = run([...sess(t0, 120), ...off(t0 + 7200), ...off(t0 + 7260)]);

  // Lücke: fünf Minuten fehlen (Modul neu geladen), pilot_off beendet.
  const g0 = 1796490000;
  const lv = { ...live, soc0: 41, real0: 47.5 };
  const gapTicks = Array.from({ length: 10 }, (_, i) => [g0 + 60 * i + (i < 5 ? 0 : 460), metrics(i, lv)]);
  const gapLines = run([...gapTicks, [g0 + 1000, metrics(10, { ...lv, pilot: false, state: 'done' })]]);

  // L mitten in der Datei: ein Schreibvorgang nach Ausfall der SD-Karte beginnt mit der L-Zeile.
  const l0 = 1796500000;
  const lostRaw = run([...sess(l0, 12, { soc0: 41, real0: 47.5 }), [l0 + 600, metrics(10, { ...live, soc0: 41, real0: 47.5, pilot: false, state: 'done' })]]);
  const lostLines = [...lostRaw.slice(0, 8), mod.lineL(l0 + 241, 3), ...lostRaw.slice(8)];

  // Offen: ohne E-Zeile, die letzte Zeile ist abgeschnitten.
  const o0 = 1796480000;
  const openLines = run(sess(o0, 10, { soc0: 41, real0: 47.5 }));
  const openText = text(openLines).slice(0, -30);

  // Plugin 1.1 beim Laden ohne Zündung: Zellen, Fühler, Ladegerät und Sollstrom veraltet.
  const n0 = 1796510000;
  const nocells = run(sess(n0, 8, { soc0: 57, real0: 63, kwh0: 3, volt: 359.6, amp: 5.9, kw: -2.12, v12: 15.13 }),
    ['v.b.c.voltage', 'v.b.c.temp', 'xse.v.nlg6.temp.coolingplate', 'xse.v.nlg6.temp.socket', 'xse.v.nlg6.dc.hv', 'xse.v.nlg6.amps.setpoint']);

  // Pufferüberlauf: der erste Schreibvorgang danach beginnt mit L vor K (wie flush()).
  const v0 = 1796520000;
  const full = run([...sess(v0, 10, { soc0: 50, real0: 56 }), [v0 + 600, metrics(10, { ...live, soc0: 50, real0: 56, pilot: false, state: 'done' })]]);
  const capped = mod.capBuffer(full, 1200);
  const overflow = [mod.lineL(v0 + 660, capped.dropped), ...capped.lines];

  // Frische Zellspannungen, veraltete Temperaturen: neun leere Temperaturfelder in Z.
  const s0 = 1796530000;
  const staleTemp = run([...sess(s0, 12, { soc0: 60, real0: 66 }), [s0 + 720, metrics(12, { ...live, soc0: 60, real0: 66, pilot: false, state: 'done' })]], ['v.b.c.temp']);

  return {
    'charge_complete.csv': text(complete),
    'charge_gap.csv': text(gapLines),
    'charge_lost.csv': text(lostLines),
    'charge_open.csv': openText,
    'charge_nocells.csv': text(nocells),
    'charge_overflow.csv': text(overflow),
    'charge_staletemp.csv': text(staleTemp),
  };
}

test('Testdateien der App stimmen mit dem Ausgabeformat des Plugins überein', () => {
  const built = buildFixtures();
  for (const [name, content] of Object.entries(built)) {
    const path = FIXTURE_DIR + name;
    if (process.env.UPDATE_FIXTURES === '1') writeFileSync(path, content);
    assert.ok(existsSync(path), `${name} fehlt (UPDATE_FIXTURES=1 node --test ovms-plugin/)`);
    assert.equal(readFileSync(path, 'utf8'), content, `${name} weicht vom Plugin-Format ab`);
  }
  // Plugin-Format, auf das sich der Parser stützt.
  assert.match(built['charge_overflow.csv'], /^L,\d+,\d+\nK,1,/);
  const z = built['charge_staletemp.csv'].split('\n').find((l) => l[0] === 'Z').split(',');
  assert.equal(z.length, 2 + 93 + 9);
  assert.deepEqual(z.slice(2 + 93), Array(9).fill(''));
  const zc = built['charge_complete.csv'].split('\n').find((l) => l[0] === 'Z').split(',');
  assert.ok(zc.slice(2 + 93).every((x) => /^\d+$/.test(x)), 'Temperaturen ganzzahlig in 0,1 Grad');
});
