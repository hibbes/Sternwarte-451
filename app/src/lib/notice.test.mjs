// Tests fuer den einmaligen Starthinweis (Sicherheitsrunde S6). Laufen mit: npm test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { NOTICE, NOTICE_VERSION, noticeDue } from './notice.ts';

const all = () => [NOTICE.title, NOTICE.intro, ...NOTICE.items.map(i => i.lead + i.text), NOTICE.footer];
const items = () => NOTICE.items.map(i => i.lead + i.text);
const item = re => {
  const hit = items().find(t => re.test(t));
  assert.ok(hit, `kein Punkt passt zu ${re}:\n${items().join('\n')}`);
  return hit;
};

test('Hinweis erscheint, bis die aktuelle Version bestaetigt ist', () => {
  assert.equal(noticeDue(0), true);
  assert.equal(noticeDue(NOTICE_VERSION - 1), true);
  assert.equal(noticeDue(NOTICE_VERSION), false);
  // Eine neuere App hat schon bestaetigt: nicht noch einmal fragen.
  assert.equal(noticeDue(NOTICE_VERSION + 1), false);
});

test('Titel, Einleitung und letzte Zeile wie im Plan', () => {
  assert.equal(NOTICE.title, 'Bevor es losgeht');
  assert.equal(
    NOTICE.intro,
    'Sternwarte 451ED ist ein privates Hobbyprojekt: experimentell, ohne Gewähr und nicht mit smart, Mercedes-Benz oder dem OVMS-Projekt verbunden.',
  );
  assert.equal(NOTICE.footer, 'Lizenz, Haftung und Herkunft: siehe README.');
});

test('Nur am stehenden Fahrzeug, nie waehrend der Fahrt', () => {
  const t = item(/^Nur am stehenden Fahrzeug/);
  for (const w of ['Zündung an', 'nicht fahrbereit', 'Feststellbremse', 'Nie während der Fahrt']) {
    assert.ok(t.includes(w), `${w} fehlt: ${t}`);
  }
});

test('Ab Werk nur Lesen, Loeschen erst nach CAN-Write und Rueckfrage', () => {
  const t = item(/^Ab Werk wird nur gelesen\./);
  assert.match(t, /„CAN-Write“/);
  assert.match(t, /fragt jedes Mal nach/);
  assert.match(t, /springt bei jedem Start zurück/);
});

test('Loeschen: Werkstatt, Sicherheitsmodule mit zweiter Rueckfrage, Airbag gar nicht', () => {
  const t = item(/^Löschen behebt keinen Fehler/);
  assert.match(t, /Hinweise für die Werkstatt/);
  for (const w of ['Hochvolt-Batterie', 'Crash-Hochvoltabschaltung', 'ESP/ABS', 'Lenkung', 'Fachwerkstatt']) {
    assert.ok(t.includes(w), `${w} fehlt: ${t}`);
  }
  // Mareks Entscheidung: sicherheitsrelevante Module loeschbar, aber nur mit zweiter
  // Rueckfrage; den Airbag loescht die App nicht.
  assert.match(t, /zweiten Rückfrage/);
  assert.match(t, /Airbag gar nicht/);
});

test('Loeschsperre nur fuer die Steuergeraete, die der Code sperrt', () => {
  // Die Sperre haengt am Modul (ecus.json "safety"), nicht am Code: Ein Isolationsfehler
  // im Ladegeraet (P0DAA) loescht "Alle Fehler löschen" ohne zweite Rueckfrage.
  const ecus = JSON.parse(readFileSync(new URL('../../core/data/ecus.json', import.meta.url), 'utf8'));
  assert.deepEqual(ecus.filter(e => e.safety).map(e => e.name),
    ['Batterie (BMS)', 'Crash-Hochvoltabschaltung (CSHV)', 'ESP / ABS', 'Elektrische Lenkung (EPS)']);
  const t = item(/^Löschen behebt keinen Fehler/);
  const lock = t.split(/(?<=\.) /).find(x => /zweiten Rückfrage/.test(x));
  assert.ok(lock, t);
  assert.doesNotMatch(lock, /Isolation/, lock);
  for (const w of ['Hochvolt-Batterie', 'Crash-Hochvoltabschaltung', 'ESP/ABS', 'Lenkung']) {
    assert.ok(lock.includes(w), `${w} fehlt: ${lock}`);
  }
  // Isolation bleibt Werkstattempfehlung, ausdruecklich ohne Sperre.
  assert.match(t, /Isolation in anderen Steuergeräten, etwa im Ladegerät, löscht sie ohne zweite Rückfrage/);
});

test('Eigentuemer, Reifendruck, Hochvolt und OVMS-Neustart', () => {
  assert.match(item(/^Nur am eigenen Fahrzeug/), /Zustimmung des Eigentümers/);
  assert.equal(
    item(/^Reifendrücke/),
    'Reifendrücke in dieser App ersetzen nicht die Reifendruckkontrolle des Fahrzeugs. Maßgeblich ist die Warnlampe im Kombiinstrument.',
  );
  assert.match(item(/^Hochvolt ist lebensgefährlich\./), /keine Anleitung für Arbeiten am Fahrzeug/);
  const ovms = item(/Dauerlast neu starten/);
  assert.match(ovms, /ohne erkennbare Folgen/);
  assert.match(ovms, /garantiert ist das nicht/);
  assert.doesNotMatch(all().join(' '), /harmlos|folgenlos/);
});

test('Keine Gedankenstriche, echte Umlaute', () => {
  for (const t of all()) {
    assert.doesNotMatch(t, /[\u2013\u2014]/, t);
    assert.doesNotMatch(t, /Zuendung|Rueckfrage|Loeschen|fuer|Gewaehr|Eigentuemer|waehrend|Massgeblich|gefaehrlich/i, t);
  }
});

// Textaenderung heisst: Version erhoehen, damit der Hinweis einmal neu erscheint. Die
// Pruefsumme haelt den Text der aktuellen Version fest; wer ihn aendert, muss beides
// anfassen.
// Version 2: Loeschsperre nennt die gesperrten Steuergeraete, Isolation ohne Sperre.
// Version 3: Die App heisst Sternwarte 451ED.
// Version 4: Punkt "Akkuwerte" zur Zellwerte-Karte (Freigabe Marek 23.10.2026).
const FINGERPRINT = {
  1: '5b9c9b38a79edc0d', 2: '4308cf6969c9244b', 3: '9236be71f9bb8b9d', 4: 'ab290fcde7c92a75',
};

test('Geaenderter Text braucht eine neue Hinweisversion', () => {
  const sum = createHash('sha256').update(JSON.stringify(NOTICE)).digest('hex').slice(0, 16);
  assert.equal(
    FINGERPRINT[NOTICE_VERSION], sum,
    `Hinweistext geändert: NOTICE_VERSION erhöhen und hier ${NOTICE_VERSION + 1}: '${sum}' eintragen`,
  );
});
