// Tests fuer die reinen Anzeige-Helfer. Laufen ohne Zusatzpakete mit dem
// Node-Testlauf (Node ab 23.6 liest TypeScript direkt): npm test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  formatKm, timesLine, timesTitle, timesText, hasStoredTimes, visibleHint, withTimes,
  ecuIcon, KWP_TIMES_OFF, TIMES_FOOTER,
  formatBar, rdksStateText, rdksStateTone, tyreSourceText, wheelValue, tyreFrameTitle,
  tyreStateText, TYRE_DISCLAIMER,
} from './format.ts';

// Geschuetztes Leerzeichen: Tausendergruppen und Einheit brechen nicht um.
const NB = String.fromCharCode(0xa0);

// Zeitangaben, wie sie der Tauri-Teil liefert (RDKS-Mitschnitt vom 26.09.2026).
const D164 = {
  first_km: 79328, last_km: 80432, count: 19, cycles_since_last: 10, cycles_saturated: false,
  sensor_id: '05CE89B', extra_raw: '', lead_raw: 0, wheel: 'hinten links', more_raw: '',
};
const D131 = {
  first_km: 79152, last_km: 79152, count: 1, cycles_since_last: 255, cycles_saturated: true,
  sensor_id: null, extra_raw: '00000001', lead_raw: 0, wheel: null, more_raw: '',
};
const A279 = {
  first_km: 79152, last_km: 80416, count: 16, cycles_since_last: 13, cycles_saturated: false,
  sensor_id: null, extra_raw: '', lead_raw: 1, wheel: null, more_raw: '',
};
// Ladegeraet NLG6 (UDS 19 06, 26.09.): Record 01 plus weitere Records roh.
const P0D28 = {
  first_km: 80432, last_km: 80432, count: 9, cycles_since_last: 40, cycles_saturated: false,
  sensor_id: null, extra_raw: '', lead_raw: 1, wheel: null, more_raw: '02 02 04 6B 01 03',
};

test('Kilometer mit geschuetzten Tausender-Leerzeichen', () => {
  assert.equal(formatKm(79328), `79${NB}328${NB}km`);
  assert.equal(formatKm(952), `952${NB}km`);
  assert.equal(formatKm(0), `0${NB}km`);
  // Groesster moeglicher Wert: 0xFFFF * 16 km.
  assert.equal(formatKm(1048560), `1${NB}048${NB}560${NB}km`);
});

test('Zeitangaben mit Sensor-ID und Rad, Kilometer als ca.-Werte', () => {
  assert.equal(
    timesLine(D164),
    `19× aufgetreten · zuerst bei ca. 79${NB}328${NB}km · zuletzt bei ca. 80${NB}432${NB}km · vor 10 Fahrzyklen · Sensor 05CE89B (hinten links)`,
  );
});

test('UDS-Zeitangaben wie im Plan (NLG6)', () => {
  assert.equal(
    timesLine(P0D28),
    `9× aufgetreten · zuerst bei ca. 80${NB}432${NB}km · zuletzt bei ca. 80${NB}432${NB}km · vor 40 Fahrzyklen`,
  );
});

test('gesaettigte Fahrzyklen und rohe Zusatzbytes', () => {
  assert.equal(
    timesLine(D131),
    `1× aufgetreten · zuerst bei ca. 79${NB}152${NB}km · zuletzt bei ca. 79${NB}152${NB}km · vor 255 oder mehr Fahrzyklen · Zusatz 00000001`,
  );
});

test('ohne Sensor-ID und Zusatzbytes nur die Grunddaten', () => {
  assert.equal(
    timesLine(A279),
    `16× aufgetreten · zuerst bei ca. 79${NB}152${NB}km · zuletzt bei ca. 80${NB}416${NB}km · vor 13 Fahrzyklen`,
  );
});

test('Fahrzyklen: 255 ohne Saettigungsflag, Einzahl, laufender Zyklus', () => {
  // Nur das Flag zaehlt; 255 allein ist ein gewoehnlicher Wert.
  assert.match(timesLine({ ...A279, cycles_since_last: 255 }), / · vor 255 Fahrzyklen$/);
  assert.match(timesLine({ ...A279, cycles_since_last: 1 }), / · vor 1 Fahrzyklus$/);
  assert.match(timesLine({ ...A279, cycles_since_last: 0 }), / · im laufenden Fahrzyklus$/);
});

test('Tooltip: erstes Byte roh, weitere Datensaetze roh', () => {
  assert.match(timesTitle(A279), /\b01\b/);
  assert.match(timesTitle({ ...A279, lead_raw: 0xab }), /\bAB\b/);
  assert.doesNotMatch(timesTitle(A279), /Weitere/);
  assert.match(timesTitle(P0D28), /Weitere Datensätze roh: 02 02 04 6B 01 03/);
});

test('Ergebnis je Fehler: gelesen, nicht gespeichert, abgelehnt, roh, keine Antwort', () => {
  assert.equal(timesText({ kind: 'Stored', value: P0D28 }), timesLine(P0D28));
  assert.equal(timesText({ kind: 'NotStored' }), 'Keine Zeitangaben gespeichert.');
  assert.equal(timesText({ kind: 'Missing' }), 'Zeitangaben nicht gelesen (keine Antwort).');
  assert.equal(
    timesText({ kind: 'Rejected', value: 0x31 }),
    'Zeitangaben vom Steuergerät abgelehnt (NRC 0x31).',
  );
  assert.equal(
    timesText({ kind: 'Unreadable', value: '0D 28 FB' }),
    'Zeitangaben nicht deutbar, roh: 0D 28 FB',
  );
  assert.equal(timesText({ kind: 'Unreadable', value: '' }), 'Zeitangaben nicht deutbar (leere Antwort).');
});

function card(times) {
  return {
    name: 'Ladegerät (NLG6)', icon: 'plug', address: '0x61A / 0x483', state: { kind: 'Faults' },
    faults: times.map(t => ({ display: 'P0D28-FB', times: t })), hint: null, sensor_ids: [],
    is_kwp: false, times_note: null,
  };
}

test('Fusszeile nur, wenn mindestens ein Fehler Zeitangaben hat', () => {
  assert.equal(hasStoredTimes(card([null])), false);
  assert.equal(hasStoredTimes(card([{ kind: 'NotStored' }, { kind: 'Missing' }])), false);
  assert.equal(hasStoredTimes(card([{ kind: 'NotStored' }, { kind: 'Stored', value: P0D28 }])), true);
  assert.equal(
    TIMES_FOOTER,
    'Datum und Uhrzeit speichern die Steuergeräte nicht, nur den Kilometerstand (auf 16 km genau).',
  );
});

// Sicherheitsrunde S7: der KWP-Mitschnitt ist aus, der Knopf sagt warum.
test('Erklaerung am gesperrten Knopf der KWP-Module', () => {
  assert.equal(
    KWP_TIMES_OFF,
    'Vorübergehend aus: Bei diesem Modul gehen Zeitangaben nur über einen experimentellen Mitschnitt, und der ließ das OVMS am 26.09. neu starten.',
  );
  assert.doesNotMatch(KWP_TIMES_OFF, /harmlos/);
});

function rdks(kind, hint = 'Antwortet nur bei eingeschalteter Zündung.') {
  return {
    name: 'Reifendruckkontrolle (RDKS)', icon: 'tyre', address: '0x6B8 / 0x4F8',
    state: { kind }, faults: [], hint, sensor_ids: [], is_kwp: true, times_note: null,
  };
}

test('Hinweis nur, wenn das Modul nicht antwortet oder der Bus schlaeft', () => {
  assert.equal(visibleHint(rdks('NoResponse')), 'Antwortet nur bei eingeschalteter Zündung.');
  assert.equal(visibleHint(rdks('Asleep')), 'Antwortet nur bei eingeschalteter Zündung.');
  assert.equal(visibleHint(rdks('Ok')), null);
  assert.equal(visibleHint(rdks('Faults')), null);
  assert.equal(visibleHint({ ...rdks('Error'), state: { kind: 'Error', value: 'ssh' } }), null);
  assert.equal(visibleHint(rdks('NoResponse', null)), null);
});

function nlg6(faults) {
  return { ...card([]), faults: faults.map(([code, dtc_hex]) => ({ display: code, dtc_hex, times: null })) };
}

test('Zeitabfrage: Ergebnis je Code in die Karte, Fehlerliste bleibt stehen', () => {
  const ecu = nlg6([['P0D28-FB', '0D28FB'], ['U0100-00', 'C10000']]);
  const out = { times: [{ kind: 'Stored', value: P0D28 }, { kind: 'Missing' }], note: null };
  const r = withTimes(ecu, ['0D28FB', 'C10000'], out);
  assert.deepEqual(r.faults.map(f => f.display), ['P0D28-FB', 'U0100-00']);
  assert.deepEqual(r.faults[0].times, { kind: 'Stored', value: P0D28 });
  assert.deepEqual(r.faults[1].times, { kind: 'Missing' });
  assert.equal(r.state.kind, 'Faults');
  assert.equal(r.times_note, null);
  // Die alte Karte bleibt unveraendert (Svelte-Zustand wird neu zugewiesen).
  assert.equal(ecu.faults[0].times, null);
});

test('Zeitabfrage ohne Ergebnis: nur der Hinweis, Fehler und fruehere Zeitangaben bleiben', () => {
  const ecu = nlg6([['B1088', '9088']]);
  ecu.faults[0].times = { kind: 'NotStored' };
  const note = 'Zeitangaben gibt es bei diesem Modul nur über den experimentellen Mitschnitt.';
  const r = withTimes(ecu, ['9088'], { times: [], note });
  assert.deepEqual(r.faults[0].times, { kind: 'NotStored' });
  assert.equal(r.times_note, note);
});

test('Zeitabfrage: Antwort zu einem Code, der nicht auf der Karte steht, wird ignoriert', () => {
  const ecu = nlg6([['P0D28-FB', '0D28FB']]);
  const out = { times: [{ kind: 'NotStored' }, { kind: 'Stored', value: P0D28 }], note: null };
  const r = withTimes(ecu, ['C10000', '0D28FB'], out);
  assert.equal(r.faults.length, 1);
  assert.deepEqual(r.faults[0].times, { kind: 'Stored', value: P0D28 });
});

test('Jedes Steuergeraet aus ecus.json hat ein eigenes Symbol', () => {
  const ecus = JSON.parse(readFileSync(new URL('../../core/data/ecus.json', import.meta.url), 'utf8'));
  for (const e of ecus) assert.notEqual(ecuIcon(e.icon), ecuIcon('gibt-es-nicht'), e.name);
  // Unbekanntes Symbol: Fragezeichen statt leerer Kachel.
  assert.equal(ecuIcon('gibt-es-nicht'), '❓');
});

// Reifendruck-Karte (tyre_pressures), Werte wie aus dem echten Frame 55 e0 04 66 64 ff ff fe
// und der Metrik v.t.pressure 2.725,2.775,3.05,3.225bar.
test('Druck in bar mit zwei Nachkommastellen und Komma', () => {
  assert.equal(formatBar(255), `2,55${NB}bar`);
  assert.equal(formatBar(225), `2,25${NB}bar`);
  // 2,5 kPa je Schritt: 217,5 kPa sind 2,175 bar, gerundet 2,18.
  assert.equal(formatBar(217.5), `2,18${NB}bar`);
  assert.equal(formatBar(305), `3,05${NB}bar`);
  assert.equal(formatBar(0), `0,00${NB}bar`);
});

test('RDKS-Zustand als Zeile ueber den Raedern', () => {
  assert.equal(rdksStateText('Normal'), 'normal');
  assert.equal(rdksStateText('Fault'), 'Störung, Warnlampe angefordert');
  assert.equal(rdksStateText('FaultNoLamp'), 'Störung gemeldet, keine Warnlampe');
  assert.equal(rdksStateText('PressureLoss'), 'Druckverlust, Warnlampe angefordert');
  assert.equal(rdksStateText('Startup'), 'Hochlauf');
  // v.e.on steht vielleicht erst bei Fahrbereitschaft auf yes (doc/rdks_451.md).
  assert.equal(rdksStateText('IgnitionOff'), 'Zündung aus oder nicht fahrbereit');
  assert.equal(rdksStateText('IgnitionUnknown'), 'Zündzustand unbekannt (Metrik v.e.on fehlt)');
  // Bei Zündung an kommt jede Sekunde ein Frame; fehlt er, läuft das RE-Werkzeug nicht.
  assert.equal(rdksStateText('NoFrame'), 'keine RDKS-Botschaft empfangen (Plugin tpms451 geladen?)');
  assert.equal(rdksStateText('Unavailable'), 'vorübergehend nicht verfügbar (meist nach langer Standzeit)');
  assert.equal(rdksStateText('Unknown'), 'nicht deutbar (Rohframe im Tooltip)');
});

test('Farbe der Zustandszeile: normal, Warnung, neutral', () => {
  assert.equal(rdksStateTone('Normal'), 'ok');
  for (const s of ['Fault', 'FaultNoLamp', 'PressureLoss']) assert.equal(rdksStateTone(s), 'bad', s);
  // Nicht verfügbar und nicht deutbar sind kein Normalbetrieb: neutral, nie grün.
  for (const s of ['Startup', 'IgnitionOff', 'IgnitionUnknown', 'NoFrame', 'Unavailable', 'Unknown']) {
    assert.equal(rdksStateTone(s), 'muted', s);
  }
});

test('Herkunft je Rad', () => {
  assert.equal(tyreSourceText('Current'), 'aktuell');
  assert.equal(tyreSourceText('LastKnown'), 'letzter bekannter Wert');
  assert.equal(tyreSourceText('NoSignal'), 'noch kein Signal (Sensoren senden erst beim Fahren)');
  // Ohne aktuellen Frame keine Aussage über die Sensoren.
  assert.equal(tyreSourceText('NoValue'), 'kein gespeicherter Wert');
});

function tyreReport(state, sources) {
  return {
    available: true, state, frame: null,
    wheels: sources.map((source, i) => ({ label: `Rad ${i}`, kpa: source === 'LastKnown' ? 250 : null, source, warn: false })),
  };
}

test('Zustandszeile nennt den letzten bekannten Stand nur, wenn es ihn gibt', () => {
  const some = ['LastKnown', 'NoValue', 'NoValue', 'NoValue'];
  const none = ['NoValue', 'NoValue', 'NoValue', 'NoValue'];
  assert.equal(tyreStateText(tyreReport('IgnitionOff', some)), 'Zündung aus oder nicht fahrbereit: letzter bekannter Stand');
  assert.equal(tyreStateText(tyreReport('IgnitionOff', none)), 'Zündung aus oder nicht fahrbereit');
  assert.equal(tyreStateText(tyreReport('IgnitionUnknown', some)), 'Zündzustand unbekannt (Metrik v.e.on fehlt): letzter bekannter Stand');
  assert.equal(tyreStateText(tyreReport('IgnitionUnknown', none)), 'Zündzustand unbekannt (Metrik v.e.on fehlt)');
  // Bei laufendem RDKS steht die Herkunft je Rad, die Zeile bleibt der Zustand.
  assert.equal(tyreStateText(tyreReport('Normal', ['Current', 'Current', 'Current', 'LastKnown'])), 'normal');
  assert.equal(tyreStateText(tyreReport('NoFrame', some)), 'keine RDKS-Botschaft empfangen (Plugin tpms451 geladen?)');
});

test('Wert je Rad: bar oder ausdruecklich kein Wert', () => {
  const w = { label: 'vorne links', kpa: 255, source: 'Current', warn: false };
  assert.equal(wheelValue(w), `2,55${NB}bar`);
  assert.equal(wheelValue({ ...w, kpa: null, source: 'NoSignal' }), 'kein Wert');
});

test('Rohframe als Tooltip', () => {
  assert.equal(
    tyreFrameTitle('55 e0 04 66 64 ff ff fe'),
    'Letzter 0x2FF-Frame (TPM_A1): 55 e0 04 66 64 ff ff fe',
  );
  assert.match(tyreFrameTitle(null), /^Kein 0x2FF-Frame im OVMS/);
});

// Sicherheitsrunde S5: Die Reifendruck-Karte ersetzt nicht die Reifendruckkontrolle.
test('Hinweis der Reifendruck-Karte nennt die Warnlampe als massgeblich', () => {
  assert.equal(
    TYRE_DISCLAIMER,
    'Die Anzeige ersetzt nicht die Reifendruckkontrolle des Fahrzeugs. Maßgeblich ist die Warnlampe im Kombiinstrument.',
  );
});

test('Reifendruck-Karte zeigt den Hinweis immer, auch ohne Antwort vom OVMS', () => {
  const card = readFileSync(new URL('components/TyreCard.svelte', import.meta.url), 'utf8');
  // Ausserhalb von {#if report.available}: direkt vor dem schliessenden Kartenrahmen.
  assert.match(card, /\{TYRE_DISCLAIMER\}<\/p>\s*<\/div>\s*<style>/);
});

test('Plugin tpms451.js traegt denselben Satz im Kopfkommentar', () => {
  const plugin = readFileSync(new URL('../../../ovms-plugin/tpms451.js', import.meta.url), 'utf8');
  const head = plugin.slice(0, plugin.indexOf('*/')).replace(/\s+/g, ' ');
  // Das Plugin ist reines ASCII (laeuft auf dem OVMS), daher "Massgeblich".
  assert.ok(
    head.includes(TYRE_DISCLAIMER.replace('Maß', 'Mass')),
    'Satz fehlt im Kopfkommentar von ovms-plugin/tpms451.js',
  );
});
