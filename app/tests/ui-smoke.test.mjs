// Oberflaechentest der gebauten Seite in einem headless Chrome, mit einer Tauri-Attrappe
// (ui-mock.js) statt des OVMS. Prueft Sperren, Ladeanzeige und Fehlermeldungen, die sich
// nur im Zusammenspiel der Komponenten zeigen. Braucht `npm run build` vorher und ein
// installiertes Chrome/Chromium (sonst wird der Test uebersprungen). Eigener Server auf
// einem freien Port, eigenes Chrome-Profil im Temp-Verzeichnis, beides wird wieder
// abgeraeumt. Aufruf: npm run test:ui
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import { readFileSync, existsSync, mkdtempSync, rmSync } from 'node:fs';
import { spawnSync, spawn } from 'node:child_process';
import { tmpdir } from 'node:os';
import { join, extname, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';
import { NOTICE_VERSION } from '../src/lib/notice.ts';

const here = fileURLToPath(new URL('.', import.meta.url));
const build = join(here, '..', 'build');
const chrome = process.env.CHROME || ['google-chrome-stable', 'google-chrome', 'chromium', 'chromium-browser']
  .find(c => spawnSync('which', [c]).status === 0);
const skip = !chrome ? 'kein Chrome gefunden (CHROME setzen)'
  : !existsSync(join(build, 'index.html')) ? 'erst npm run build' : false;

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json' };
let server, base, profile;

before(async () => {
  if (skip) return;
  profile = mkdtempSync(join(tmpdir(), 'sternwarte-ui-'));
  server = http.createServer((req, res) => {
    const path = decodeURIComponent(new URL(req.url, 'http://x').pathname);
    let body;
    if (path === '/mock.js') body = readFileSync(join(here, 'ui-mock.js'));
    else if (path === '/' || path === '/index.html') {
      body = readFileSync(join(build, 'index.html'), 'utf8')
        .replace('<head>', '<head><script src="./mock.js"></script>');
    } else {
      const file = normalize(join(build, path));
      if (!file.startsWith(build) || !existsSync(file)) { res.writeHead(404); res.end(); return; }
      body = readFileSync(file);
    }
    res.writeHead(200, { 'content-type': TYPES[extname(path)] || 'text/html' });
    res.end(body);
  });
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  base = `http://127.0.0.1:${server.address().port}`;
});

after(() => {
  server?.close();
  if (profile) rmSync(profile, { recursive: true, force: true });
});

/** Spielt ein Szenario ab und liefert die Momentaufnahmen aus ui-mock.js. */
function run(scenario) {
  return new Promise((resolve, reject) => {
    const args = ['--headless=new', '--disable-gpu', '--no-first-run', `--user-data-dir=${profile}`,
      '--virtual-time-budget=9000', '--dump-dom', `${base}/index.html?s=${scenario}`];
    const p = spawn(chrome, args, { stdio: ['ignore', 'pipe', 'ignore'] });
    let out = '';
    p.stdout.on('data', d => { out += d; });
    const timer = setTimeout(() => p.kill('SIGKILL'), 60_000);
    p.on('close', () => {
      clearTimeout(timer);
      const m = out.match(/PROBE([\s\S]*?)END/);
      if (!m) return reject(new Error(`${scenario}: keine Momentaufnahme`));
      resolve(JSON.parse(m[1].replaceAll('&quot;', '"').replaceAll('&amp;', '&').replaceAll('&lt;', '<').replaceAll('&gt;', '>')));
    });
  });
}

const count = (calls, cmd) => calls.filter(c => c === cmd).length;

test('Auslesen schlaegt fehl: Anzeige weg, Knoepfe frei, Meldung sichtbar', { skip }, async () => {
  const [s] = await run('readAllFail');
  assert.equal(s.busy, null);
  assert.match(s.toast ?? '', /Auslesen fehlgeschlagen: SSH weg/);
  assert.ok(s.buttons.includes('[ ] Fehler auslesen'), s.buttons.join(' | '));
  assert.ok(s.buttons.includes('[ ] Reifendruck'), s.buttons.join(' | '));
  assert.ok(s.buttons.includes('[ ] HV-Akku'), s.buttons.join(' | '));
});

test('Alle loeschen schlaegt fehl: Rueckfrage zu, Knoepfe frei, Meldung', { skip }, async () => {
  const [s] = await run('clearAllFail');
  assert.equal(s.busy, null);
  assert.equal(count(s.calls, 'clear_all'), 1, s.calls.join(' '));
  assert.equal(count(s.calls, 'clear_dtc'), 0, s.calls.join(' '));
  assert.match(s.toast ?? '', /Löschen fehlgeschlagen: SSH weg/);
  assert.ok(!s.buttons.some(b => b.endsWith('Ja, alle')), s.buttons.join(' | '));
  assert.ok(s.buttons.includes('[ ] Alle Fehler löschen'), s.buttons.join(' | '));
});

test('Alle loeschen laesst sicherheitsrelevante Module aus und nennt sie', { skip }, async () => {
  const [s] = await run('clearAllSkipsSafety');
  // Mit der Karte (das Backend loescht nur, was sie zeigt).
  assert.deepEqual(s.clears, ['Klimaregelung:alle:01 90 88 20']);
  assert.match(s.toast ?? '', /Befund gespeichert: \/daten\/befunde\/2026-09-26_08-39-14_Klimaregelung\.json/);
  assert.match(s.toast ?? '', /ESP \/ ABS übersprungen \(sicherheitsrelevant\), bitte einzeln löschen/);
  assert.match(s.toast ?? '', /Airbag \/ Rückhaltesysteme \(sehr wahrscheinlich\) übersprungen \(nur lesend/);
  // Loeschknopf je Karte: das Sicherheitsmodul einzeln ja, das Airbag-Modul nie. Die
  // Klima-Karte ist nach dem Loeschen fehlerfrei und hat keinen mehr.
  assert.equal(s.buttons.filter(b => b.endsWith('Fehler löschen')).length, 1, s.buttons.join(' | '));
});

test('Alle loeschen: ein Aufruf fuer alle Module, jede Karte mit neuem Stand', { skip }, async () => {
  const [s] = await run('clearAllTwo');
  assert.equal(count(s.calls, 'clear_all'), 1, s.calls.join(' '));
  assert.equal(count(s.calls, 'clear_dtc'), 0, s.calls.join(' '));
  assert.deepEqual(s.clears, ['Klimaregelung:alle:01 90 88 20', 'Schalthebel:alle:01 90 88 20']);
  assert.equal(s.toast, 'Löschen fertig: 2 ok. Befunde gespeichert in /daten/befunde.');
  assert.ok(s.cards.every(c => !c.buttons.some(b => b.endsWith('Fehler löschen'))), JSON.stringify(s.cards));
});

test('Alle loeschen ohne Stillstand: Grund genannt, kein Befund, Karten bleiben', { skip }, async () => {
  const [s] = await run('clearAllMoving');
  assert.equal(s.toast, 'Nur am stehenden Fahrzeug: Das OVMS meldet 12km/h. Nichts gelöscht. '
    + 'ESP / ABS übersprungen (sicherheitsrelevant), bitte einzeln löschen.');
  const klima = s.cards.find(c => c.name === 'Klimaregelung');
  assert.ok(klima.buttons.includes('[ ] Fehler löschen'), klima.buttons.join(' | '));
});

test('Rueckfragen im Fenster: Abbrechen hat den Fokus, Sicherheitsmodul mit zweiter Stufe', { skip }, async () => {
  const [start, cwAsk, cwOn, stage1, stage2, cleared, escaped, cwOff] = await run('dialogs');
  // Nach dem Start: Nur-Lesen, keine Rueckfrage offen. Der Schalter ist ein Knopf mit Rolle
  // switch (per Tastatur bedienbar), Beschriftung links Nur-Lesen, rechts CAN-Write.
  assert.equal(start.cw, false);
  assert.equal(start.dialog, null);
  assert.deepEqual([start.cwTag, start.cwRole, start.cwLabel], ['BUTTON', 'switch', 'CAN-Write']);
  assert.equal(start.actions.at(-1), '[ ] Nur-Lesen CAN-Write');
  // CAN-Write einschalten fragt nach, der Schalter bleibt bis zur Bestaetigung aus.
  assert.match(cwAsk.dialog ?? '', /CAN-Write einschalten\?.*Schreibzugriff.*Nur am stehenden Fahrzeug/);
  assert.equal(cwAsk.focus, 'Abbrechen');
  assert.equal(cwAsk.cw, false);
  assert.equal(cwOn.cw, true);
  assert.equal(cwOn.dialog, null);
  // Stufe 1 mit dem Wortlaut aus dem Plan, Fokus auf Abbrechen.
  assert.match(stage1.dialog ?? '', /^Fehlerspeicher von ESP \/ ABS löschen\? Löschen behebt keinen Fehler\./);
  assert.match(stage1.dialog ?? '', /Nur am eigenen Fahrzeug oder mit Zustimmung des Eigentümers\./);
  assert.equal(stage1.focus, 'Abbrechen');
  assert.deepEqual(stage1.dialogButtons, ['Abbrechen', 'Ja, löschen']);
  // Stufe 2 beim Sicherheitsmodul, noch kein Loeschen.
  assert.match(stage2.dialog ?? '', /^ESP \/ ABS ist sicherheitsrelevant\..*Trotzdem löschen\?/);
  assert.ok(stage2.buttons.includes('[ ] Ja, trotzdem löschen'), stage2.buttons.join(' | '));
  assert.equal(stage2.focus, 'Abbrechen');
  // Stufe 2 dreht die Knoepfe: Wo in Stufe 1 "Ja, löschen" lag, liegt jetzt "Abbrechen".
  assert.deepEqual(stage2.dialogButtons, ['Ja, trotzdem löschen', 'Abbrechen']);
  assert.deepEqual(stage2.clears, []);
  // Erst nach Stufe 2 geht das Loeschen mit confirmSafety raus.
  assert.deepEqual(cleared.clears, ['ESP / ABS:true:01 90 88 20']);
  assert.equal(cleared.dialog, null);
  // Escape schliesst die Rueckfrage, ohne zu loeschen.
  assert.equal(escaped.dialog, null);
  assert.deepEqual(escaped.clears, ['ESP / ABS:true:01 90 88 20']);
  // Ausschalten geht ohne Rueckfrage.
  assert.equal(cwOff.cw, false);
  assert.equal(cwOff.dialog, null);
});

test('Doppelklick auf "Ja, löschen" eines Sicherheitsmoduls loescht nicht', { skip }, async () => {
  const [s] = await run('dblPoint');
  assert.equal(count(s.calls, 'clear_dtc'), 0, s.calls.join(' '));
  assert.deepEqual(s.clears, []);
  // Der zweite Klick traf etwas, nur nicht die Bestaetigung der Stufe 2.
  const hit = s.calls.find(c => c.startsWith('hit:'));
  assert.ok(hit && hit !== 'hit:Ja, trotzdem löschen', s.calls.join(' '));
});

test('Stufe 2 zaehlt weder Doppelklick noch Klick kurz nach dem Oeffnen', { skip }, async () => {
  const [early, later] = await run('dblDirect');
  assert.deepEqual(early.clears, [], early.calls.join(' '));
  assert.match(early.dialog ?? '', /^ESP \/ ABS ist sicherheitsrelevant\./);
  // Ein bewusster Klick nach der Sperrzeit loescht wie gewohnt.
  assert.deepEqual(later.clears, ['ESP / ABS:true:01 90 88 20']);
  assert.equal(later.dialog, null);
});

test('Reifendruck schlaegt fehl: Meldung statt Stille', { skip }, async () => {
  const [s] = await run('tyresFail');
  assert.equal(s.busy, null);
  assert.match(s.toast ?? '', /Reifendruck nicht gelesen: SSH weg/);
});

test('Reifendruck-Karte nennt die Warnlampe als massgeblich, auch ohne Antwort', { skip }, async () => {
  const [s] = await run('tyresShown');
  assert.match(s.tyre ?? '', /keine Antwort vom OVMS/);
  assert.match(s.tyre ?? '', /Die Anzeige ersetzt nicht die Reifendruckkontrolle des Fahrzeugs\. Maßgeblich ist die Warnlampe im Kombiinstrument\./);
});

test('HV-Akku: Ladeanzeige, Karte unter dem Reifendruck, Kennzahlen und auffaellige Zellen', { skip }, async () => {
  const [busy, shown] = await run('cellsShown');
  // Waehrend der Abfrage: eigener Text, alle OVMS-Knoepfe gesperrt.
  assert.match(busy.busy ?? '', /^Lese Zellwerte …/);
  assert.equal(busy.status, 'Lese Zellwerte …');
  for (const b of ['[x] Fehler auslesen', '[x] Reifendruck', '[x] HV-Akku']) {
    assert.ok(busy.buttons.includes(b), busy.buttons.join(' | '));
  }
  assert.equal(shown.busy, null);
  assert.equal(count(shown.calls, 'cell_values'), 1, shown.calls.join(' '));
  // Ladestand und SOH gehen ohne eigene Sitzung ins Dashboard, die Kilometer bleiben.
  assert.match(shown.dash ?? '', /^Ladestand 98,5 % echt 97,1 % Gesundheit \(SOH\) 95,1 % .* Gesamtkilometer 12 345 km aktuell Aktualisieren$/);
  assert.equal(count(shown.calls, 'vehicle_status'), 0, shown.calls.join(' '));
  assert.deepEqual(shown.listOrder, ['tyre', 'cells']);
  const t = shown.cells ?? '';
  assert.match(t, /^🔋 Hochvoltakku aktuell /);
  assert.match(t, /Ladestand \(Anzeige\) 98,5 % echter Ladestand 97,1 %/);
  assert.match(t, /Gesundheit \(SOH\) 95,1 % Schätzung des BMS aus der schwächsten Zelle/);
  // Kacheln: letzte Messung (v.b.p.voltage.min/max, v.b.p.temp.min/max), keine Werte seit dem
  // Neustart.
  assert.match(t, /Zellspannung \(Mittel\) 4,130 V zuletzt gemessen: tiefste 4,108 V \(Zelle 62\), höchste 4,136 V \(Zelle 92\) Spreizung 28 mV/);
  assert.match(t, /Temperatur 15,0 bis 16,4 °C zuletzt gemessen, Mittel 15,7 °C/);
  assert.match(t, /Kapazität je Zelle \(Mittel\) 50,0 Ah/);
  assert.match(t, /Letzte Kapazitätsmessung vor weniger als einem Tag Güte der Schätzung 0,75 von 1/);
  // Auffaellig: 63 (Warnstufe 1 und schwaechste), dann 62 und 75 nach Kapazitaet; beide
  // teilen ihre Kapazitaet mit vier weiteren Zellen, die Liste sagt das.
  assert.match(t, /Auffällige Zellen Zelle 63 schwächste Zelle Spannung 4,110 V \(-20 mV\) · Kapazität 49,5 Ah \(-1,1 %\) · größte Abweichung -43 mV · Warnstufe: Warnung Zelle 62 zweitschwächste Zelle, gleiche Kapazität wie Zelle 42, 47, 75, 82 und 84 Spannung 4,108 V \(-22 mV\) .* Zelle 75 drittschwächste Zelle, gleiche Kapazität wie Zelle 42, 47, 62, 82 und 84 Spannung /);
  // Neun Fuehler als Liste (im Text ohne Trenner aneinander).
  assert.match(t, /Temperaturfühler 1: 15,0 °C ?2: 15,8 °C.*9: 15,6 °C/);
  assert.match(t, /Tiefst- und Höchstwerte je Zelle und je Fühler, größte Abweichung und Warnstufe gelten seit dem letzten Neustart des OVMS \(vor 27 Tagen\) oder dem letzten Zurücksetzen der Statistik, die kleinste Kapazität je Zelle seit dem Neustart\./);
  assert.match(t, /Alle 93 Zellen als Tabelle/);
  assert.match(t, /Die Werte meldet das Batteriesteuergerät über das OVMS\. Sie ersetzen keine Prüfung des Akkus in einer Fachwerkstatt mit Hochvolt-Qualifikation\.$/);
});

test('HV-Akku: Diagramm mit Balken je Zelle, Hervorhebungen, Tooltip und Umschalter', { skip }, async () => {
  const [, shown, hovered, left, capacity, picked] = await run('cellsShown');
  const c = shown.cellsChart;
  assert.ok(c, 'Diagramm fehlt');
  assert.equal(c.role, 'img');
  assert.equal(c.label, 'Abweichung der 93 Zellspannungen vom Packmittel 4,130 V: tiefste Zelle 62 mit -22 mV, '
    + 'höchste Zelle 92 mit +6 mV. Hervorgehoben: Zelle 63 (Warnung, schwächste Zelle), Zelle 62 '
    + '(zweitschwächste Zelle, gleiche Kapazität wie Zelle 42, 47, 75, 82 und 84), Zelle 75 '
    + '(drittschwächste Zelle, gleiche Kapazität wie Zelle 42, 47, 62, 82 und 84).');
  assert.equal(c.bars, 93);
  // Warnstufe vor Rang: 63 ist gelb, 62 und 75 tragen den Akzent.
  assert.deepEqual([c.warn, c.weak, c.alarm], [[63], [62, 75], []]);
  assert.deepEqual(c.fills, { normal: 'rgb(188, 197, 211)', weak: 'rgb(22, 181, 166)', warn: 'rgb(237, 161, 0)' });
  // 62 liegt direkt neben 63: nur eine Nummer, die andere nennen Liste und Tooltip.
  assert.deepEqual(c.labels, ['63', '75']);
  assert.equal(c.title, 'Abweichung vom Packmittel (4,130 V) in mV');
  // Legende: Gleichstand und Vorrang der Warnstufe stehen dabei (63 traegt Gelb statt Akzent).
  assert.equal(c.legend, 'Zelle drei schwächste nach Kapazität, bei Gleichstand nach kleinster Kapazität '
    + 'seit Neustart Warnung Zelle 63 gehört auch zu den schwächsten (Farbe der Warnstufe)');
  assert.equal(c.checked, 'Spannung');
  assert.deepEqual(c.modes, ['[ ] Spannung', '[ ] Kapazität']);
  assert.equal(c.tip, null);
  // Zeiger ueber Zelle 63: alle Werte der Zelle.
  assert.equal(hovered.cellsChart.tip, 'Zelle 63 Spannung 4,110 V (-20 mV) Tiefst / Höchst 3,404 V / 4,183 V '
    + 'größte Abweichung -43 mV Kapazität 49,5 Ah (-1,1 %) kleinste Kapazität 44,9 Ah Warnstufe Warnung '
    + 'Rang schwächste Zelle');
  assert.equal(left.cellsChart.tip, null);
  // Kapazitaet: Abweichung in % vom Mittel, dieselben Hervorhebungen.
  const k = capacity.cellsChart;
  assert.equal(k.checked, 'Kapazität');
  assert.equal(k.title, 'Abweichung von der mittleren Kapazität (50,0 Ah) in %');
  assert.match(k.label, /^Abweichung der 93 Zellkapazitäten vom Mittel 50,0 Ah: kleinste Zelle 63 mit -1,1 %, größte Zelle 22 mit \+1,2 %\./);
  assert.deepEqual([k.warn, k.weak], [[63], [62, 75]]);
  // Tastatur: der Zellwaehler hat den Fokus, der Tooltip zeigt die gewaehlte Zelle.
  assert.equal(picked.focusClass, 'pick');
  assert.match(picked.cellsChart.tip ?? '', /^Zelle 62 Spannung 4,108 V \(-22 mV\) .* Rang zweitschwächste Zelle gleiche Kapazität wie Zelle 42, 47, 75, 82 und 84$/);
  assert.ok(!picked.calls.some(x => /FEHLT/.test(x)), picked.calls.join(' '));
});

test('HV-Akku bei schlafendem Auto: letzter Stand, Messalter zum Stand der Abfrage', { skip }, async () => {
  const [s, hovered] = await run('cellsAsleep');
  const t = s.cells ?? '';
  assert.match(t, /^🔋 Hochvoltakku letzter Stand, Auto schläft /);
  assert.match(t, /Gesundheit \(SOH\) 86,5 %/);
  assert.match(t, /Zellspannung \(Mittel\) 4,165 V zuletzt gemessen: tiefste 4,146 V \(Zelle 62\), höchste 4,170 V \(Zelle 18\) Spreizung 24 mV/);
  assert.match(t, /Temperatur 15,2 bis 16,5 °C/);
  // Die 6 Tage meldet das BMS bei der letzten Abfrage, die App zaehlt nichts hinzu.
  assert.match(t, /Letzte Kapazitätsmessung vor 6 Tagen \(Stand der letzten Abfrage\) Güte der Schätzung 0,67 von 1/);
  // Schwaechste der aelteren Messung: 63, 62, 93, jede fuer sich.
  assert.match(t, /Auffällige Zellen Zelle 63 schwächste Zelle Spannung .* Zelle 62 zweitschwächste Zelle Spannung .* Zelle 93 drittschwächste Zelle Spannung /);
  assert.doesNotMatch(t, /gleiche Kapazität wie/);
  const c = s.cellsChart;
  assert.equal(c.bars, 93);
  assert.deepEqual([c.warn, c.weak, c.alarm], [[63], [62, 93], []]);
  assert.equal(c.legend, 'Zelle drei schwächste nach Kapazität Warnung Zelle 63 gehört auch zu den schwächsten (Farbe der Warnstufe)');
  assert.match(hovered.cellsChart.tip ?? '', /^Zelle 93 Spannung 4,148 V .* Rang drittschwächste Zelle$/);
  assert.ok(!hovered.calls.some(x => /FEHLT/.test(x)), hovered.calls.join(' '));
});

test('HV-Akku mit Luecken: kein Wert, Kapazitaet gesperrt, Balken nur mit Spannung', { skip }, async () => {
  const [s, after] = await run('cellsGaps');
  const t = s.cells ?? '';
  assert.match(t, /^🔋 Hochvoltakku Frische unbekannt /);
  assert.match(t, /Gesundheit \(SOH\) kein Wert/);
  assert.match(t, /Temperatur kein Wert zuletzt gemessen, Mittel 15,7 °C/);
  assert.match(t, /Kapazität je Zelle \(Mittel\) kein Wert/);
  // Ohne Kapazitaeten keine schwaechsten Zellen: auffaellig nur nach Warnstufe, Alarm zuerst.
  assert.match(t, /Auffällige Zellen Zelle 30 Spannung .* Warnstufe: Alarm Zelle 63 Spannung .* Kapazität: kein Wert .* Warnstufe: Warnung /);
  assert.doesNotMatch(t, /zweitschwächste|drittschwächste| schwächste Zelle/);
  assert.match(t, /Temperaturfühler .*4: 15,4 °C \(Warnung\)/);
  const c = s.cellsChart;
  assert.deepEqual(c.modes, ['[ ] Spannung', '[x] Kapazität']);
  assert.equal(c.checked, 'Spannung');
  // Zellen 5 bis 7 ohne Spannung: kein Balken.
  assert.equal(c.bars, 90);
  assert.deepEqual([c.warn, c.weak, c.alarm], [[63], [], [30]]);
  assert.match(c.label, /^Abweichung der 90 Zellspannungen .* Hervorgehoben: Zelle 30 \(Alarm\), Zelle 63 \(Warnung\)\.$/);
  // Legende ohne Eintrag fuer die schwaechsten Zellen (kein Balken traegt den Akzent).
  assert.equal(c.legend, 'Zelle Warnung Alarm');
  // Der gesperrte Umschalter laesst sich nicht waehlen.
  assert.equal(after.cellsChart.checked, 'Spannung');
  assert.equal(after.cellsChart.bars, 90);
});

test('HV-Akku mit Antwort, aber ohne Zellwerte: keine Aussage zu Warnstufen', { skip }, async () => {
  const [s] = await run('cellsEmpty');
  const t = s.cells ?? '';
  assert.match(t, /^🔋 Hochvoltakku letzter Stand, Auto schläft /);
  assert.match(t, /Das OVMS meldet keine Zellspannungen und keine Zellkapazitäten\./);
  assert.doesNotMatch(t, /Auffällige Zellen|Keine Zelle mit Warnstufe|Warnung und Alarm setzt|gelten seit/);
  assert.equal(s.cellsChart, null);
  assert.match(t, /Die Werte meldet das Batteriesteuergerät über das OVMS\. Sie ersetzen keine Prüfung des Akkus in einer Fachwerkstatt mit Hochvolt-Qualifikation\.$/);
});

test('Ladevorgaenge: Ladeanzeige, Liste, Einzelansicht mit und ohne Zellwerte', { skip }, async () => {
  const [start, busy, list, detail, noCells] = await run('chargeShown');
  // Beim Start nur lokal (charge_sessions), leer: keine Karte.
  assert.equal(start.charge, null);
  assert.match(busy.busy ?? '', /^Hole Ladevorgänge …/);
  assert.ok(busy.buttons.includes('[x] Ladevorgänge'), busy.buttons.join(' | '));
  assert.equal(count(list.calls, 'charge_fetch'), 1, list.calls.join(' '));
  const t = list.charge ?? '';
  assert.match(t, /3 Ladevorgänge geholt, 2 auf dem OVMS aufgeräumt\./);
  assert.match(t, /05\.12\.2026, \d\d:\d\d Uhr 1 h 25 min 41 % bis 80 % 12,3 kWh höchste 7,1 kW Zellspanne 18 mV/);
  assert.match(t, /läuft noch oder wurde unterbrochen/);
  assert.match(t, /Verlauf bei 80 %/);
  assert.match(t, /Hinweise zu den Ladedateien \(1\)/);
  assert.match(t, /Gemessen am Akku\. Netzseite und Wirkungsgrad liefert das OVMS bei diesem Fahrzeug nicht\.$/);
  assert.doesNotMatch(t, /Keine Zellwerte/);
  // Einzelansicht: Leistung/Ladestand (Luecke = zwei Stuecke) und Zellspanne mit drei Linien.
  const [power, cellsPlot] = detail.chargeChart;
  assert.equal(power.lines.length, 2);
  assert.ok(power.lines.every(l => l.parts === 2), JSON.stringify(power));
  assert.equal(cellsPlot.lines.length, 3);
  assert.notEqual(power.lines[0].stroke, power.lines[1].stroke);
  assert.match(detail.charge ?? '', /Fünf schwächste Zellen ZelleAbweichung vom Mittel63-43 mV62-30 mV/);
  assert.match(detail.charge ?? '', /Ladesteckdosekein Wert/);
  // Ohne Zellwerte: Hinweis statt Zelldiagramme, nur das Leistungsdiagramm.
  assert.match(noCells.charge ?? '', /Keine Zellwerte: Das Batteriesteuergerät hat beim Laden nicht geantwortet\./);
  assert.equal(noCells.chargeChart.length, 1);
  assert.match(noCells.charge ?? '', /läuft noch oder wurde unterbrochen/);
});

test('Ladevorgaenge ohne Antwort vom OVMS: Notiz, keine Erfolgsmeldung', { skip }, async () => {
  const [s] = await run('chargeNoAnswer');
  assert.match(s.charge ?? '', /Keine Antwort vom OVMS\./);
  assert.doesNotMatch(s.charge ?? '', /geholt/);
});

test('HV-Akku schlaegt fehl: Meldung, Anzeige weg, Knoepfe frei', { skip }, async () => {
  const [s] = await run('cellsFail');
  assert.equal(s.busy, null);
  assert.match(s.toast ?? '', /Zellwerte nicht gelesen: SSH weg/);
  assert.ok(s.buttons.includes('[ ] HV-Akku'), s.buttons.join(' | '));
  assert.ok(s.buttons.includes('[ ] Fehler auslesen'), s.buttons.join(' | '));
  assert.equal(s.cells, null);
});

test('HV-Akku ohne Antwort: Pille und Fusszeile, kein Diagramm', { skip }, async () => {
  const [s] = await run('cellsNoAnswer');
  assert.equal(s.cells, '🔋 Hochvoltakku keine Antwort vom OVMS Die Werte meldet das Batteriesteuergerät '
    + 'über das OVMS. Sie ersetzen keine Prüfung des Akkus in einer Fachwerkstatt mit Hochvolt-Qualifikation.');
  assert.equal(s.cellsChart, null);
});

test('Ein Modul loeschen schlaegt fehl: Karte wieder bedienbar, Meldung', { skip }, async () => {
  const [s] = await run('clearOneFail');
  assert.equal(s.busy, null);
  assert.match(s.toast ?? '', /Löschen fehlgeschlagen: SSH weg/);
  // Rueckfrage zu, beide Karten wieder mit ihrem Loeschknopf.
  assert.ok(!s.buttons.some(b => b.endsWith('Ja, löschen')), s.buttons.join(' | '));
  assert.equal(s.buttons.filter(b => b === '[ ] Fehler löschen').length, 2, s.buttons.join(' | '));
});

test('Bestaetigung "Ja, löschen" ist gesperrt, solange eine andere Abfrage laeuft', { skip }, async () => {
  const [during, afterClick] = await run('confirmWhileBusy');
  assert.equal(during.busy?.startsWith('Lese Reifendruck'), true, during.busy);
  assert.ok(during.buttons.includes('[x] Ja, löschen'), during.buttons.join(' | '));
  assert.equal(count(afterClick.calls, 'clear_dtc'), 0, 'keine zweite SSH-Sitzung parallel');
});

test('KWP-Zeitangaben gesperrt mit Erklaerung, UDS liest weiter', { skip }, async () => {
  const [kwpClicked, udsRead] = await run('kwpTimesOff');
  const klima = kwpClicked.cards.find(c => c.name === 'Klimaregelung');
  const nlg6 = kwpClicked.cards.find(c => c.name === 'Ladegerät (NLG6)');
  assert.ok(klima.buttons.includes('[x] Zeitangaben lesen'), klima.buttons.join(' | '));
  assert.match(klima.text, /Vorübergehend aus: .*experimentellen Mitschnitt/);
  // Keine Rueckfrage, kein Aufruf: der gesperrte Knopf tut nichts.
  assert.equal(kwpClicked.dialog, null);
  assert.ok(!kwpClicked.calls.some(c => c.startsWith('read_times')), kwpClicked.calls.join(' '));
  assert.ok(nlg6.buttons.includes('[ ] Zeitangaben lesen'), nlg6.buttons.join(' | '));
  assert.doesNotMatch(nlg6.text, /Vorübergehend aus/);
  // UDS: genau ein Aufruf, nie experimentell.
  assert.deepEqual(udsRead.calls.filter(c => c.startsWith('read_times:')), ['read_times:Ladegerät (NLG6):false']);
});

test('Starthinweis vor der ersten Verbindung, erst Verstanden verbindet', { skip }, async () => {
  const [open, afterEsc, done] = await run('noticeFirst');
  assert.match(open.dialog ?? '', /^Bevor es losgeht Sternwarte 451ED ist ein privates Hobbyprojekt/);
  assert.match(open.dialog ?? '', /Lizenz, Haftung und Herkunft: siehe README\. Beenden Verstanden$/);
  assert.ok(open.buttons.includes('[ ] Beenden') && open.buttons.includes('[ ] Verstanden'), open.buttons.join(' | '));
  // Fokus auf der Ueberschrift (langer Text), keiner der Knoepfe ist vorgewaehlt.
  assert.equal(open.focusTag, 'H2');
  // Die Seite dahinter ist gesperrt, und noch keine SSH-Sitzung.
  assert.equal(open.inert, true);
  assert.equal(count(open.calls, 'load_config'), 0, open.calls.join(' '));
  assert.equal(count(open.calls, 'test_connection'), 0, open.calls.join(' '));
  // Escape ist keine Antwort.
  assert.match(afterEsc.dialog ?? '', /^Bevor es losgeht/);
  // Verstanden: Version merken, dann erst Zugangsdaten laden und verbinden.
  assert.equal(done.dialog, null);
  assert.equal(done.inert, false);
  const c = done.calls;
  assert.ok(c.includes(`notice_version=${NOTICE_VERSION}`), c.join(' '));
  assert.ok(c.indexOf('save_notice') < c.indexOf('test_connection'), c.join(' '));
});

test('Beenden im Starthinweis schliesst die App ohne Verbindung', { skip }, async () => {
  const [s] = await run('noticeQuit');
  assert.equal(count(s.calls, 'quit_app'), 1, s.calls.join(' '));
  assert.equal(count(s.calls, 'save_notice'), 0, s.calls.join(' '));
  assert.equal(count(s.calls, 'test_connection'), 0, s.calls.join(' '));
});

test('Hinweisversion nicht lesbar: Hinweis erscheint', { skip }, async () => {
  const [s] = await run('noticeLoadFails');
  assert.match(s.dialog ?? '', /^Bevor es losgeht/);
  assert.equal(count(s.calls, 'test_connection'), 0, s.calls.join(' '));
});

test('Schon bestaetigter Hinweis erscheint nicht, die App verbindet wie bisher', { skip }, async () => {
  const [idle] = await run('whileReading');
  assert.equal(idle.dialog, null);
  assert.equal(idle.inert, false);
  assert.equal(count(idle.calls, 'save_notice'), 0, idle.calls.join(' '));
  assert.ok(idle.calls.includes('test_connection'), idle.calls.join(' '));
});

test('Knoepfe behalten ihren Text, die Live-Region steht schon vor der Abfrage', { skip }, async () => {
  const [idle, reading] = await run('whileReading');
  // Die Region ist da, bevor sich ihr Inhalt aendert, sonst sagen Screenreader nichts an.
  assert.equal(idle.status, '');
  assert.equal(idle.statusInBusy, false);
  assert.equal(reading.status, 'Lese Steuergeräte …');
  assert.equal(reading.statusInBusy, false);
  // Kein Textwechsel auf den Knoepfen: die Leiste springt nicht, die Anzeige sagt, was laeuft.
  assert.deepEqual(reading.actions.slice(0, 4),
    ['[x] Fehler auslesen', '[x] Reifendruck', '[x] HV-Akku', '[x] Ladevorgänge']);
});

// Das eigene Auto (Einstellungen, "Dein smart"). Farben als berechnete CSS-Werte.
const MAREK = { body: 'rgb(22, 23, 26)', tridion: 'rgb(185, 190, 197)', roof: 'rgb(46, 47, 51)' };
const RED_COUPE = { body: 'rgb(200, 16, 46)', tridion: 'rgb(43, 43, 46)', roof: 'rgb(27, 39, 51)' };

test('Ladeanzeige faehrt in den Farben des eigenen Autos', { skip }, async () => {
  const [s] = await run('vehicleShown');
  assert.match(s.busy ?? '', /^Lese Steuergeräte/);
  assert.deepEqual(s.cars, [{ moving: true, ...RED_COUPE }]);
});

test('Auto nicht lesbar: Ladeanzeige faehrt Mareks smart', { skip }, async () => {
  const [s] = await run('vehicleLoadFails');
  assert.match(s.busy ?? '', /^Lese Steuergeräte/);
  assert.deepEqual(s.cars, [{ moving: true, ...MAREK }]);
});

test('Einstellungen: Farben waehlen, Vorschau folgt, jede Wahl gespeichert, ohne SSH', { skip }, async () => {
  const [open, picked, free, closed] = await run('vehicleSettings');
  assert.match(open.settings ?? '', /Dein smart/);
  assert.match(open.settings ?? '', /Tridion Silber/);
  assert.match(open.settings ?? '', /Karosserie Schwarz/);
  // Die Vorschau steht still, in Mareks Farben.
  assert.deepEqual(open.cars, [{ moving: false, ...MAREK }]);
  // Rot, dann Coupe, dann schwarzer Tridion: drei Speicherungen, Vorschau zieht mit.
  assert.deepEqual(picked.cars, [{ moving: false, ...RED_COUPE }]);
  assert.deepEqual(picked.vehicleSaves.map(v => JSON.parse(v)), [
    { tridion: '#b9bec5', body: '#c8102e', cabrio: true },
    { tridion: '#b9bec5', body: '#c8102e', cabrio: false },
    { tridion: '#2b2b2e', body: '#c8102e', cabrio: false },
  ]);
  assert.match(picked.settings ?? '', /Karosserie Rot/);
  // Freie Farbe ueber das Hexfeld.
  assert.deepEqual(JSON.parse(free.vehicleSaves.at(-1)), { tridion: '#2b2b2e', body: '#123456', cabrio: false });
  assert.equal(free.cars[0].body, 'rgb(18, 52, 86)');
  assert.match(free.settings ?? '', /Karosserie frei/);
  // Nur der Verbindungstest beim Start, keiner fuer die Farben.
  assert.equal(count(closed.calls, 'test_connection'), 1, closed.calls.join(' '));
  assert.ok(!closed.calls.some(c => /FEHLT/.test(c)), closed.calls.join(' '));
  assert.equal(closed.settings, null);
});

test('Auto nicht gespeichert: Meldung im Dialog', { skip }, async () => {
  const [s] = await run('vehicleSaveFails');
  assert.match(s.settings ?? '', /Nicht gespeichert: SSH weg/);
});

// Dashboard, ehrliche Anzeige, Kippschalter, Hinweis auf den Loeschweg (Wuensche und Vorfall
// vom 23.10.2026).

test('Start mit Status: Dashboard unter der Sprechblase, ueber der Knopfleiste', { skip }, async () => {
  const [s] = await run('dashStart');
  assert.deepEqual(s.top.slice(0, 4), ['bar', 'speech', 'dash', 'actions']);
  assert.equal(s.bar, 'OVMS verbunden (h)');
  // Eine Sitzung beim Start liefert Verbindung und Dashboard.
  assert.equal(count(s.calls, 'test_connection'), 1, s.calls.join(' '));
  assert.equal(count(s.calls, 'vehicle_status'), 0, s.calls.join(' '));
  assert.equal(s.dash, 'Ladestand 100,0 % echt 98,3 % Gesundheit (SOH) 95,1 % Schätzung des '
    + 'Batteriesteuergeräts Gesamtkilometer 12 345 km Stand der letzten Abfrage, Auto schläft Aktualisieren');
  assert.doesNotMatch(s.dash, /[\u2013\u2014]/);
});

test('Aktualisieren: eigene Ladeanzeige, alles gesperrt, dann aktuelle Werte', { skip }, async () => {
  const [, busy, done] = await run('dashStart');
  assert.match(busy.busy ?? '', /^Lese Fahrzeugstatus …/);
  assert.equal(busy.status, 'Lese Fahrzeugstatus …');
  for (const b of ['[x] Aktualisieren', '[x] Fehler auslesen', '[x] Reifendruck', '[x] HV-Akku']) {
    assert.ok(busy.buttons.includes(b), busy.buttons.join(' | '));
  }
  assert.equal(done.busy, null);
  assert.equal(count(done.calls, 'vehicle_status'), 1, done.calls.join(' '));
  assert.match(done.dash ?? '', /^Ladestand 98,5 % echt 97,1 % .* Gesamtkilometer 12 346 km aktuell Aktualisieren$/);
  assert.ok(done.buttons.includes('[ ] Aktualisieren'), done.buttons.join(' | '));
});

test('Host nicht aufloesbar: Leiste und Dialog nennen den Grund, keine erfundenen Werte', { skip }, async () => {
  const [start, dialog] = await run('startNameNotResolved');
  assert.equal(start.bar, 'OVMS nicht erreichbar: Name nicht auflösbar (ovms.local)');
  assert.equal(start.barTitle, 'ssh: Could not resolve hostname ovms.local: Name or service not known');
  assert.equal(start.bubble, '🛰️ Dein smart sagt: Drück auf Auslesen, dann schaue ich nach.');
  // Kein Wert, und eine Zeile sagt, warum.
  assert.equal(start.dash, 'Ladestand kein Wert echt: kein Wert Gesundheit (SOH) kein Wert Schätzung des '
    + 'Batteriesteuergeräts Gesamtkilometer kein Wert Fahrzeugstatus nicht gelesen: Name nicht auflösbar. Aktualisieren');
  assert.match(dialog.settings ?? '', /Keine Verbindung: Name nicht auflösbar \(ovms\.local\)\. Unter Linux braucht die Namensauflösung von \.local-Namen nss-mdns \(Avahi\), sonst die Adresse eintragen\. ssh: Could not resolve hostname ovms\.local/);
  // Das Ergebnis samt Zeile von ssh steht in einer Live-Region (Screenreader sagen es an).
  assert.equal(dialog.settingsResult, 'Keine Verbindung: Name nicht auflösbar (ovms.local). Unter Linux braucht '
    + 'die Namensauflösung von .local-Namen nss-mdns (Avahi), sonst die Adresse eintragen. '
    + 'ssh: Could not resolve hostname ovms.local: Name or service not known');
  assert.equal(dialog.settingsResultLive, 'polite');
  // Die Ladeanzeige der Seite hat ihre eigene Region.
  assert.equal(dialog.status, '');
  assert.equal(dialog.hostPlaceholder, 'Name oder Adresse des OVMS, z. B. ovms.local');
  assert.equal(dialog.hostValue, 'ovms.local');
  // Gescheitert: nichts gespeichert, der Dialog bleibt offen.
  assert.equal(count(dialog.calls, 'save_config'), 0, dialog.calls.join(' '));
  assert.equal(count(dialog.calls, 'test_connection'), 2, dialog.calls.join(' '));
});

test('Noch nie verbunden: kein Dashboard, leerer Host mit Platzhalter, kein Test ohne Host', { skip }, async () => {
  const [start, opened, tried] = await run('noConfig');
  assert.equal(start.bar, 'nicht verbunden');
  assert.equal(start.dash, null);
  assert.equal(count(start.calls, 'test_connection'), 0, start.calls.join(' '));
  // Auslesen ohne Zugangsdaten oeffnet die Einstellungen.
  assert.equal(count(opened.calls, 'read_all'), 0, opened.calls.join(' '));
  assert.equal(opened.hostValue, '');
  assert.equal(opened.hostPlaceholder, 'Name oder Adresse des OVMS, z. B. ovms.local');
  // Die Live-Region steht schon leer im Dialog, bevor eine Meldung kommt.
  assert.equal(opened.settingsResult, '');
  assert.match(tried.settings ?? '', /Erst Name oder Adresse des OVMS eintragen\./);
  assert.equal(tried.settingsResult, 'Erst Name oder Adresse des OVMS eintragen.');
  assert.equal(count(tried.calls, 'test_connection'), 0, tried.calls.join(' '));
});

const NO_ROUTE = 'ssh: connect to host h port 22: No route to host';

test('Lauter Error-Karten: "Ich erreiche das OVMS nicht.", Leiste nicht verbunden', { skip }, async () => {
  const [start, s] = await run('readAllErrors');
  assert.equal(start.bar, 'OVMS nicht erreichbar: keine Antwort im Netz (h)');
  assert.equal(start.barTitle, NO_ROUTE);
  assert.equal(s.bubble, '🛰️ Dein smart sagt: Ich erreiche das OVMS nicht.');
  // Dieselbe Zeile von ssh wie beim Verbindungstest: derselbe Grund.
  assert.equal(s.bar, 'OVMS nicht erreichbar: keine Antwort im Netz (h)');
  assert.equal(s.barTitle, NO_ROUTE);
  assert.equal(s.cards.length, 3);
  assert.doesNotMatch(s.bubble, /Alles sauber/);
});

test('Erst verbunden, dann lauter Error-Karten: Leiste nicht mehr verbunden, Werte als aelterer Stand', { skip }, async () => {
  const [before, s] = await run('okThenErrors');
  assert.equal(before.bar, 'OVMS verbunden (h)');
  // Die juengste Sitzung entscheidet: kein "verbunden" neben "Ich erreiche das OVMS nicht.".
  assert.equal(s.bubble, '🛰️ Dein smart sagt: Ich erreiche das OVMS nicht.');
  assert.equal(s.bar, 'OVMS nicht erreichbar (h)');
  assert.equal(s.barTitle, 'ssh: Could not resolve hostname h: Name or service not known');
  assert.equal(s.dash, 'Ladestand 100,0 % echt 98,3 % Gesundheit (SOH) 95,1 % Schätzung des '
    + 'Batteriesteuergeräts Gesamtkilometer 12 345 km älterer Stand, das OVMS hat zuletzt nicht geantwortet Aktualisieren');
  assert.equal(count(s.calls, 'vehicle_status'), 0, s.calls.join(' '));
});

test('Aktualisieren scheitert nach erfolgreichem Auslesen: Grund in Leiste und Dashboard', { skip }, async () => {
  const [read, failed, tyres, cells] = await run('refreshFails');
  assert.equal(read.bar, 'OVMS verbunden (h)');
  assert.equal(read.cards.length, 2);
  // Alte Karten mit Antwort halten die Leiste nicht mehr auf "verbunden".
  assert.equal(failed.cards.length, 2);
  assert.equal(failed.bar, 'OVMS nicht erreichbar: Gerät lehnt SSH ab (h)');
  assert.equal(failed.barTitle, 'ssh: connect to host h port 22: Connection refused');
  assert.equal(failed.dash, 'Ladestand kein Wert echt: kein Wert Gesundheit (SOH) kein Wert Schätzung des '
    + 'Batteriesteuergeräts Gesamtkilometer kein Wert Fahrzeugstatus nicht gelesen: Gerät lehnt SSH ab. Aktualisieren');
  assert.equal(failed.toast, null);
  // Reifendruck ohne Antwort belegt nichts und aendert nichts.
  assert.ok(tyres.tyre, 'Reifendruck-Karte');
  assert.equal(tyres.bar, failed.bar);
  // HV-Akku mit Antwort belegt die Verbindung wieder und fuellt Ladestand und SOH.
  assert.equal(cells.bar, 'OVMS verbunden (h)');
  assert.equal(cells.barTitle, null);
  assert.match(cells.dash ?? '', /^Ladestand 98,5 % echt 97,1 % Gesundheit \(SOH\) 95,1 % .* Gesamtkilometer kein Wert aktuell Aktualisieren$/);
  assert.equal(count(cells.calls, 'vehicle_status'), 1, cells.calls.join(' '));
});

test('Hinweis auf den Loeschweg, "Alle Fehler löschen" im Dashboard', { skip }, async () => {
  const [off, on, asked] = await run('clearHints');
  const hint = 'Löschen: oben den Schalter CAN-Write einschalten.';
  const cardOf = (snap, name) => snap.cards.find(c => c.name.startsWith(name));
  // CAN-Write aus: Hinweis an Klima und ESP, nicht am Airbag; kein "Alle Fehler löschen".
  assert.equal(off.cw, false);
  assert.ok(cardOf(off, 'Klimaregelung').text.endsWith(hint), cardOf(off, 'Klimaregelung').text);
  assert.ok(cardOf(off, 'ESP / ABS').text.endsWith(hint), cardOf(off, 'ESP / ABS').text);
  assert.ok(!cardOf(off, 'Airbag').text.includes(hint), cardOf(off, 'Airbag').text);
  assert.ok(!off.buttons.some(b => b.endsWith('Alle Fehler löschen')), off.buttons.join(' | '));
  assert.equal(off.bubble, '🛰️ Dein smart sagt: Ich hab 3 Sachen auf dem Herzen.');
  // CAN-Write an: Loeschknoepfe statt Hinweis, der Airbag nur lesend; "Alle Fehler löschen"
  // steht im Dashboard mit der Anzahl (ESP und Airbag uebersprungen).
  assert.equal(on.cw, true);
  assert.ok(on.cards.every(c => !c.text.includes(hint)), JSON.stringify(on.cards));
  assert.match(cardOf(on, 'Airbag').text, /Nur lesend: Den Fehlerspeicher dieses Moduls löscht die App nicht\./);
  assert.match(on.dash ?? '', /Aktualisieren Alle Fehler löschen 1 Fehler in 1 Modul$/);
  assert.ok(on.buttons.includes('[ ] Alle Fehler löschen'), on.buttons.join(' | '));
  assert.ok(!on.actions.some(b => b.endsWith('Alle Fehler löschen')), on.actions.join(' | '));
  // Die bisherige Rueckfrage.
  assert.match(asked.dialog ?? '', /^Fehlerspeicher von Klimaregelung löschen\? .*Übersprungen werden ESP \/ ABS \(sicherheitsrelevant, bitte einzeln löschen\) und Airbag \/ Rückhaltesysteme \(sehr wahrscheinlich\) \(nur lesend\)\./);
  assert.equal(count(asked.calls, 'clear_all'), 0, asked.calls.join(' '));
});
