// Tests fuer die ehrliche Anzeige (status.ts): Sprechblase, Verbindungsleiste, Klartext zum
// Verbindungstest und die Kacheln des Dashboards. Anlass: Am 23.10.2026 war der Host nicht
// aufloesbar, jede SSH-Sitzung scheiterte, und trotzdem stand "Alles sauber, kein Eintrag."
// in der Sprechblase und "verbunden" in der Leiste. Laufen mit: npm test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  bubbleText, silentCard, connFromCards, connReason, connLabel, connTestText, isLocalName, failedStatus,
  withCells, freshnessText, dashTiles, dashNote, BUBBLE_IDLE, BUBBLE_NO_OVMS, BUBBLE_CLEAN, BUBBLE_ASLEEP,
  MDNS_HINT, HOST_PLACEHOLDER, NO_VALUE, SOH_DASH_HINT, DASH_STALE,
} from './status.ts';
import { formatPercent } from './cells.ts';
import { formatKm } from './format.ts';

const NB = String.fromCharCode(0xa0);
// Erwartung lesbar mit normalem Leerzeichen: vor % und km und in Tausendergruppen geschuetzt.
const nb = s => s.replace(/(\d) (?=%|km|\d{3}\b)/g, `$1${NB}`);

const card = (kind, faults = 0, value) => ({
  state: value === undefined ? { kind } : { kind, value }, faults: Array(faults).fill({}),
});
const ok = () => card('Ok');
const faults = n => card('Faults', n);
const asleep = () => card('Asleep');
const silentOne = () => card('NoResponse');
const nrc = () => card('Nrc', 0, 0x11);
const NO_NAME = 'ssh: Could not resolve hostname ovms.local: Name or service not known';
const failed = () => card('Error', 0, NO_NAME);

test('Sprechblase ohne Karten: wie bisher', () => {
  assert.equal(bubbleText([]), 'Drück auf Auslesen, dann schaue ich nach.');
  assert.equal(BUBBLE_IDLE, 'Drück auf Auslesen, dann schaue ich nach.');
});

test('Sprechblase: alle Karten Error heisst, das OVMS ist nicht erreichbar', () => {
  // Der Vorfall vom 23.10.2026: vierzehn Karten, alle mit gescheiterter Sitzung.
  assert.equal(bubbleText(Array.from({ length: 14 }, failed)), 'Ich erreiche das OVMS nicht.');
  assert.equal(bubbleText([failed()]), BUBBLE_NO_OVMS);
});

test('Sprechblase: "Alles sauber" nur, wenn alle Karten geantwortet haben', () => {
  assert.equal(bubbleText([ok(), ok(), ok()]), 'Alles sauber, kein Eintrag.');
  assert.equal(BUBBLE_CLEAN, 'Alles sauber, kein Eintrag.');
  for (const quiet of [asleep, silentOne, nrc, failed]) {
    assert.notEqual(bubbleText([ok(), ok(), quiet()]), BUBBLE_CLEAN, quiet.name);
  }
});

test('Sprechblase: keine Fehler, aber Steuergeraete ohne Antwort, mit Zahl', () => {
  assert.equal(bubbleText([ok(), silentOne(), nrc(), failed()]),
    'Kein Fehler gefunden, aber 3 Steuergeräte haben nicht geantwortet.');
  assert.equal(bubbleText([ok(), silentOne()]),
    'Kein Fehler gefunden, aber 1 Steuergerät hat nicht geantwortet.');
});

test('Sprechblase: schlafender Bus mit Hinweis auf die Zuendung', () => {
  assert.equal(bubbleText([ok(), asleep(), asleep(), silentOne()]),
    'Kein Fehler gefunden, aber 3 Steuergeräte haben nicht geantwortet. '
    + 'Mein CAN-Bus schläft, schalte die Zündung ein und lies noch einmal aus.');
  assert.ok(BUBBLE_ASLEEP.includes('Zündung ein'));
});

test('Sprechblase: hat keines geantwortet, gibt es kein "Kein Fehler gefunden"', () => {
  assert.equal(bubbleText([asleep(), asleep(), silentOne()]),
    `Keines der 3 Steuergeräte hat geantwortet. ${BUBBLE_ASLEEP}`);
  assert.equal(bubbleText([silentOne()]), 'Das Steuergerät hat nicht geantwortet.');
  // Gemischt mit gescheiterten Sitzungen, aber nicht alle Error.
  assert.equal(bubbleText([failed(), silentOne()]), 'Keines der 2 Steuergeräte hat geantwortet.');
});

test('Sprechblase: Fehler gefunden, bisheriger Satz plus Zahl ohne Antwort', () => {
  assert.equal(bubbleText([faults(2), faults(4), ok()]), 'Ich hab 6 Sachen auf dem Herzen.');
  assert.equal(bubbleText([faults(1), ok()]), 'Ich hab 1 Sache auf dem Herzen.');
  assert.equal(bubbleText([faults(2), asleep(), failed(), ok()]),
    'Ich hab 2 Sachen auf dem Herzen. 2 Steuergeräte haben nicht geantwortet.');
  assert.equal(bubbleText([faults(3), nrc()]),
    'Ich hab 3 Sachen auf dem Herzen. 1 Steuergerät hat nicht geantwortet.');
});

test('Ohne Antwort zaehlen schlaeft, keine Antwort, abgelehnt und Error', () => {
  assert.deepEqual([ok(), faults(1), asleep(), silentOne(), nrc(), failed()].map(silentCard),
    [false, false, true, true, true, true]);
});

const err = (kind, detail = '') => ({ kind, detail });

test('Verbindung nach dem Auslesen: eine Karte mit Antwort heisst verbunden', () => {
  // Eine Karte belegt eine Antwort des OVMS, auch wenn das Steuergeraet schlaeft oder ablehnt;
  // ein frueherer Fehler gilt dann nicht mehr.
  for (const cards of [[ok()], [failed(), asleep()], [nrc()], [failed(), silentOne()], [faults(2)]]) {
    assert.deepEqual(connFromCards(cards, err('Unreachable', 'x')), { ok: true, error: null });
  }
  // Ohne Karten ist nichts belegt: der Zustand bleibt.
  assert.equal(connFromCards([]), null);
  assert.equal(connFromCards([], err('Timeout')), null);
});

test('Verbindung nach dem Auslesen: lauter Error-Karten heissen nicht erreichbar, auch nach "verbunden"', () => {
  // Der Vorfall: Karten da, alle Error. Frueher "verbunden", auch wenn vorher eine Verbindung
  // bestand (etwa vor einem Netzwechsel): Die juengste Sitzung entscheidet.
  assert.deepEqual(connFromCards([failed(), failed()]), { ok: false, error: err('Other', NO_NAME) });
  // Dieselbe Zeile von ssh wie beim zuletzt eingeordneten Fehler: dieselbe Ursache, der Grund bleibt.
  const known = err('NameNotResolved', NO_NAME);
  assert.deepEqual(connFromCards([failed(), failed()], known), { ok: false, error: known });
  // Eine andere Zeile: unbekannte Ursache, die Zeile steht im Tooltip.
  assert.deepEqual(connFromCards([failed()], err('Timeout', 'Zeitüberschreitung nach 25 s')),
    { ok: false, error: err('Other', NO_NAME) });
});
const bar = (extra = {}) => ({ connected: false, checking: false, checked: true, host: 'ovms.local', error: null, ...extra });

const REFUSED = 'ssh: connect to host ovms.local port 22: Connection refused';

test('Verbindungsleiste nennt den Grund, mit dem Host aus der Konfiguration', () => {
  assert.equal(connLabel(bar({ error: err('NameNotResolved') })), 'OVMS nicht erreichbar: Name nicht auflösbar (ovms.local)');
  assert.equal(connLabel(bar({ host: 'ovms.example.org', error: err('Unreachable') })),
    'OVMS nicht erreichbar: keine Antwort im Netz (ovms.example.org)');
  // Abgewiesen: Das Netz steht, nur SSH wird abgewiesen.
  assert.equal(connLabel(bar({ error: err('Unreachable', REFUSED) })), 'OVMS nicht erreichbar: Gerät lehnt SSH ab (ovms.local)');
  assert.equal(connLabel(bar({ error: err('AuthFailed') })), 'OVMS nicht erreichbar: Anmeldung abgelehnt (ovms.local)');
  assert.equal(connLabel(bar({ error: err('Timeout') })), 'OVMS nicht erreichbar: Zeitüberschreitung (ovms.local)');
  assert.equal(connLabel(bar({ error: err('SshMissing') })), 'OVMS nicht erreichbar: ssh oder sshpass fehlt (ovms.local)');
  // Unbekannte Ursache und ohne Grund: kein erfundener Grund (die Zeile von ssh steht im Tooltip).
  assert.equal(connLabel(bar({ error: err('Other', NO_NAME) })), 'OVMS nicht erreichbar (ovms.local)');
  assert.equal(connLabel(bar()), 'OVMS nicht erreichbar (ovms.local)');
});

test('Verbindungsleiste: verbunden, pruefen, nie geprueft', () => {
  assert.equal(connLabel(bar({ connected: true, error: err('Timeout') })), 'OVMS verbunden (ovms.local)');
  assert.equal(connLabel(bar({ checking: true, checked: false })), 'prüfe Verbindung (ovms.local) …');
  assert.equal(connLabel(bar({ checked: false, host: '' })), 'nicht verbunden');
});

test('Ohne bekannte Ursache kein Grund: Other, unbekannte Art, kein Fehler', () => {
  assert.equal(connReason(err('Other', 'WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!')), null);
  assert.equal(connReason(err('Neu')), null);
  assert.equal(connReason(null), null);
  // "abgewiesen" nur bei der Art Unreachable.
  assert.equal(connReason(err('Unreachable', REFUSED)), 'Gerät lehnt SSH ab');
  assert.equal(connReason(err('Unreachable', 'ssh: connect to host ovms.local port 22: CONNECTION REFUSED')), 'Gerät lehnt SSH ab');
  assert.equal(connReason(err('Other', REFUSED)), null);
  for (const d of ['ssh: connect to host ovms.local port 22: Connection timed out',
    'ssh: connect to host ovms.local port 22: No route to host',
    'ssh: connect to host ovms.local port 22: Network is unreachable']) {
    assert.equal(connReason(err('Unreachable', d)), 'keine Antwort im Netz', d);
  }
});

const down = (kind, detail = 'x') => ({ ...failedStatus('x'), error: err(kind, detail) });

test('Einstellungsdialog: Grund in Klartext, bei .local mit Hinweis auf nss-mdns', () => {
  assert.equal(connTestText(down('NameNotResolved'), 'ovms.local'),
    'Keine Verbindung: Name nicht auflösbar (ovms.local). Unter Linux braucht die Namensauflösung '
    + 'von .local-Namen nss-mdns (Avahi), sonst die Adresse eintragen.');
  assert.equal(MDNS_HINT, 'Unter Linux braucht die Namensauflösung von .local-Namen nss-mdns (Avahi), sonst die Adresse eintragen.');
  // Ohne .local kein Avahi-Hinweis.
  assert.equal(connTestText(down('NameNotResolved'), 'ovms.example.org'),
    'Keine Verbindung: Name nicht auflösbar (ovms.example.org).');
  assert.equal(connTestText(down('AuthFailed'), 'ovms.local'),
    'Keine Verbindung: Anmeldung abgelehnt (ovms.local). Modul-Passwort prüfen.');
  assert.equal(connTestText(down('Unreachable'), 'ovms.local'),
    'Keine Verbindung: keine Antwort im Netz (ovms.local). Ist das OVMS eingeschaltet und im selben Netz?');
  assert.equal(connTestText(down('Unreachable', REFUSED), 'ovms.local'),
    'Keine Verbindung: Gerät lehnt SSH ab (ovms.local). Ist SSH am OVMS eingeschaltet, und gehört die Adresse zum OVMS?');
  assert.equal(connTestText(down('Timeout'), 'ovms.local'),
    'Keine Verbindung: Zeitüberschreitung (ovms.local). Das OVMS hat nicht rechtzeitig geantwortet.');
  // ssh oder sshpass fehlt auf diesem Rechner: ohne Host.
  assert.equal(connTestText(down('SshMissing'), 'ovms.local'),
    'Keine Verbindung: ssh oder sshpass fehlt. Auf diesem Rechner ssh und sshpass installieren.');
  // Unbekannte Ursache: kein erfundener Grund, die Zeile von ssh steht im Dialog darunter.
  assert.equal(connTestText(down('Other'), 'ovms.local'), 'Keine Verbindung (ovms.local).');
  assert.equal(connTestText({ ...failedStatus('x'), error: null }, 'ovms.local'), 'Keine Verbindung (ovms.local).');
  for (const r of [down('Unreachable'), down('Unreachable', REFUSED), down('Other')]) {
    assert.doesNotMatch(connTestText(r, 'ovms.local'), /Netzverbindung|unbekannter Fehler|[\u2013\u2014]/);
  }
  assert.equal(connTestText(STATUS_ASLEEP, 'ovms.local'), 'Verbindung steht.');
});

test('.local-Namen erkennen', () => {
  assert.equal(isLocalName('ovms.local'), true);
  assert.equal(isLocalName(' OVMS.LOCAL. '), true);
  assert.equal(isLocalName('ovms.localdomain'), false);
  assert.equal(isLocalName('ovms.lan'), false);
});

test('Platzhalter im Feld Host ohne privaten Namen', () => {
  assert.equal(HOST_PLACEHOLDER, 'Name oder Adresse des OVMS, z. B. ovms.local');
});

test('Backend warf: kein Wert, Grund mit dem Text des Fehlers', () => {
  assert.deepEqual(failedStatus('SSH weg'), {
    reachable: false, error: { kind: 'Other', detail: 'SSH weg' },
    soc: null, real_soc: null, soh: null, odometer_km: null, live: null,
  });
});

/** StatusReport, wie ihn das Backend aus der echten Sitzung baut (Vertrag status::StatusReport):
 *  app/core/testdata/ovms_status_asleep_session.txt, 23.10.2026, Auto schlief. */
function fromSession(name) {
  const text = readFileSync(new URL(`../../core/testdata/${name}`, import.meta.url), 'utf8');
  const m = {};
  for (const line of text.split(/\r*\n/)) {
    const r = line.match(/^([a-z][\w.]*)\s+(\S+)$/);
    if (r) m[r[1]] = r[2];
  }
  const n = k => (k in m ? Number.parseFloat(m[k]) : null);
  const flags = ['v.e.on', 'v.c.charging'].map(k => m[k]).filter(Boolean);
  return {
    reachable: Object.keys(m).length > 0, error: null,
    soc: n('v.b.soc'), real_soc: n('xse.v.b.real.soc'), soh: n('v.b.soh'), odometer_km: n('v.p.odometer'),
    live: flags.includes('yes') ? true : flags.length ? false : null,
  };
}
const STATUS_ASLEEP = fromSession('ovms_status_asleep_session.txt');

test('Testdaten passen zum Vertrag', () => {
  assert.deepEqual(STATUS_ASLEEP, {
    reachable: true, error: null, soc: 100, real_soc: 98.3, soh: 95.1175, odometer_km: 12345, live: false,
  });
});

test('Dashboard: Kacheln aus der echten Sitzung, deutsch formatiert', () => {
  assert.deepEqual(dashTiles(STATUS_ASLEEP), {
    soc: nb('100,0 %'), realSoc: nb('echt 98,3 %'), soh: nb('95,1 %'), km: nb('12 345 km'),
    fresh: 'Stand der letzten Abfrage, Auto schläft', socMeter: 100, sohMeter: 95.1175,
  });
  assert.equal(SOH_DASH_HINT, 'Schätzung des Batteriesteuergeräts');
});

test('Dashboard: Kilometer deutsch gruppiert, gerundet', () => {
  const km = x => dashTiles({ ...STATUS_ASLEEP, odometer_km: x }).km;
  assert.equal(km(12345), nb('12 345 km'));
  assert.equal(km(987), nb('987 km'));
  assert.equal(km(1234567.6), nb('1 234 568 km'));
  assert.equal(km(0), nb('0 km'));
});

test('Dashboard: dieselben Formate wie Akku-Karte und Zeitangaben', () => {
  for (const p of [0, 4.25, 98.3, 100]) {
    assert.equal(dashTiles({ ...STATUS_ASLEEP, soc: p }).soc, formatPercent(p), String(p));
  }
  for (const k of [0, 999, 12345, 79328.4]) {
    assert.equal(dashTiles({ ...STATUS_ASLEEP, odometer_km: k }).km, formatKm(k), String(k));
  }
});

test('Dashboard ohne Status oder ohne Werte: "kein Wert", nie ein Strich', () => {
  const none = dashTiles(null);
  assert.deepEqual(none, {
    soc: 'kein Wert', realSoc: 'echt: kein Wert', soh: 'kein Wert', km: 'kein Wert', fresh: null,
    socMeter: null, sohMeter: null,
  });
  assert.equal(NO_VALUE, 'kein Wert');
  assert.deepEqual(dashTiles(failedStatus('x')), none);
  // NaN aus dem Backend gilt ebenfalls als kein Wert.
  assert.equal(dashTiles({ ...STATUS_ASLEEP, soh: Number.NaN }).soh, 'kein Wert');
  for (const t of [none, dashTiles(STATUS_ASLEEP)]) {
    assert.doesNotMatch(JSON.stringify(t), /[\u2013\u2014]/);
  }
});

test('Dashboard: Fuellstand nur zwischen 0 und 100', () => {
  assert.equal(dashTiles({ ...STATUS_ASLEEP, soc: 101.5 }).socMeter, 100);
  assert.equal(dashTiles({ ...STATUS_ASLEEP, soc: -2 }).socMeter, 0);
});

test('Dashboard nach gescheitertem Aktualisieren: Zeile mit dem Grund, Kacheln kein Wert', () => {
  assert.equal(dashNote(down('NameNotResolved')), 'Fahrzeugstatus nicht gelesen: Name nicht auflösbar.');
  assert.equal(dashNote(down('Unreachable', REFUSED)), 'Fahrzeugstatus nicht gelesen: Gerät lehnt SSH ab.');
  assert.equal(dashNote(down('Unreachable')), 'Fahrzeugstatus nicht gelesen: keine Antwort im Netz.');
  assert.equal(dashNote(failedStatus('SSH weg')), 'Fahrzeugstatus nicht gelesen.');
  // Mit Antwort oder ohne Status keine Zeile.
  assert.equal(dashNote(STATUS_ASLEEP), null);
  assert.equal(dashNote(null), null);
  assert.equal(dashTiles(down('Unreachable', REFUSED)).soc, 'kein Wert');
});

test('Dashboard: Werte einer frueheren Sitzung als aelterer Stand, wenn die juengste scheiterte', () => {
  assert.equal(DASH_STALE, 'älterer Stand, das OVMS hat zuletzt nicht geantwortet');
  for (const live of [true, false, null]) {
    const t = dashTiles({ ...STATUS_ASLEEP, live }, true);
    assert.equal(t.fresh, DASH_STALE, String(live));
    // Die Werte bleiben, nur die Frische-Zeile sagt, wie alt sie sind.
    assert.equal(t.soc, dashTiles(STATUS_ASLEEP).soc);
  }
  // Ohne Antwort im Status selbst: kein Wert und keine Frische-Zeile (dort steht dashNote).
  assert.equal(dashTiles(down('Timeout'), true).fresh, null);
  assert.equal(dashTiles(null, true).fresh, null);
  assert.equal(dashTiles({ ...STATUS_ASLEEP, live: true }).fresh, 'aktuell');
});

test('Frische: aktuell, letzter Stand oder nichts', () => {
  assert.equal(freshnessText(true), 'aktuell');
  assert.equal(freshnessText(false), 'Stand der letzten Abfrage, Auto schläft');
  assert.equal(freshnessText(null), null);
  assert.equal(dashTiles({ ...STATUS_ASLEEP, live: true }).fresh, 'aktuell');
});

const pack = { soc: 98.5, real_soc: 97.1, soh: 95.1175 };
const cellsAwake = { available: true, live: true, cells: [], temps: [], pack, stats_since_secs: 1 };

test('HV-Akku liefert Ladestand und SOH ins Dashboard, Kilometer bleiben', () => {
  assert.deepEqual(withCells(STATUS_ASLEEP, cellsAwake), {
    reachable: true, error: null, soc: 98.5, real_soc: 97.1, soh: 95.1175, odometer_km: 12345, live: true,
  });
  // Ohne Status vorher: Kilometer kein Wert.
  assert.equal(withCells(null, cellsAwake).odometer_km, null);
  // Nach einem gescheiterten Status belegt die Akku-Sitzung die Antwort.
  const after = withCells(failedStatus('x'), cellsAwake);
  assert.equal(after.reachable, true);
  assert.equal(after.error, null);
});

test('HV-Akku ohne Antwort aendert das Dashboard nicht', () => {
  const none = { ...cellsAwake, available: false, live: null };
  assert.equal(withCells(STATUS_ASLEEP, none), STATUS_ASLEEP);
  assert.equal(withCells(null, none), null);
});
