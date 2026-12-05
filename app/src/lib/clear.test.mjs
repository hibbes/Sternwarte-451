// Tests fuer den Loeschlauf ueber mehrere Module ("Alle Fehler löschen"). Laufen ohne
// Zusatzpakete mit dem Node-Testlauf: npm test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  clearSummary, clearMessage, clearAllPlan, clearable, clearQuestion, safetyQuestion, clearAllQuestion,
  afterYes, CAN_WRITE_QUESTION, confirmCounts, CONFIRM_ARM_MS, clearAllCount, CLEAR_HINT, showClearHint,
} from './clear.ts';

// Antwort des Backends je Modul (ClearOut), wie clear_dtc und clear_all sie liefern: die
// Meldung ohne Pfad, der Befund steht in `befund`.
const res = (name, ok, befund = `/daten/befunde/2026-09-26_08-39-14_${name}.json`) => ({
  name, ok, message: ok ? `${name} gelöscht.` : `${name} nicht gelöscht. Keine Antwort vom Steuergerät.`,
  report: null, befund,
});
const run = (results, error = null) => ({ results, error });

test('Ein Modul: Meldung mit dem Pfad des Befunds, genau einmal', () => {
  assert.equal(clearMessage(res('Klimaregelung', true)),
    'Klimaregelung gelöscht. Befund gespeichert: /daten/befunde/2026-09-26_08-39-14_Klimaregelung.json.');
  // Ohne Befund (nichts gelesen, abgelehnt, kein Stillstand) nur die Meldung.
  const stop = { name: 'Klimaregelung', ok: false, report: null, befund: null,
    message: 'Nur am stehenden Fahrzeug: Das OVMS meldet 12km/h. Nichts gelöscht.' };
  assert.equal(clearMessage(stop), stop.message);
});

test('Alle loeschen: Zusammenfassung einer Sitzung, Fehlschlaege mit Grund', () => {
  const out = run([res('A', true), res('B', false), res('C', true)]);
  assert.equal(clearSummary(out),
    'Löschen fertig: 2 ok, 1 fehlgeschlagen. B nicht gelöscht. Keine Antwort vom Steuergerät. '
    + 'Befunde gespeichert in /daten/befunde.');
});

test('Kein Stillstand: nichts geloescht, kein Befund genannt', () => {
  const msg = 'Nur am stehenden Fahrzeug: Das OVMS meldet 12km/h. Nichts gelöscht.';
  const t = clearSummary(run([], msg), { safety: ['ESP / ABS'] });
  assert.equal(t, `${msg} ESP / ABS übersprungen (sicherheitsrelevant), bitte einzeln löschen.`);
  // Genau die Antwortform des Backends: Meldung ohne Pfad, kein Befund.
  assert.doesNotMatch(t, /Befund/);
});

test('Zusammenfassung fuer den Hinweis', () => {
  assert.equal(clearSummary(run([res('A', true, null), res('B', true, null)])), 'Löschen fertig: 2 ok.');
  assert.equal(clearSummary(run([res('A', true, null), res('B', false, null)])),
    'Löschen fertig: 1 ok, 1 fehlgeschlagen. B nicht gelöscht. Keine Antwort vom Steuergerät.');
  assert.equal(clearSummary(run([])), 'Nichts gelöscht.');
});

const card = (name, faults, extra = {}) =>
  ({ name, faults: Array.from({ length: faults }, () => ({})), safety: false, read_only: false, ...extra });

test('Alle loeschen ueberspringt sicherheitsrelevante Module und merkt sie sich', () => {
  const plan = clearAllPlan([
    card('Klimaregelung', 2), card('ESP / ABS', 1, { safety: true }), card('Kombiinstrument', 0),
    card('Batterie (BMS)', 3, { safety: true }), card('Schalthebel', 1),
  ]);
  assert.deepEqual(plan.names, ['Klimaregelung', 'Schalthebel']);
  assert.deepEqual(plan.safety, ['ESP / ABS', 'Batterie (BMS)']);
  // Nur die Fehler der Module, die wirklich geloescht werden.
  assert.equal(plan.faults, 3);
  assert.deepEqual(plan.readOnly, []);
});

test('Alle loeschen ueberspringt Nur-Lese-Module (Airbag)', () => {
  const airbag = 'Airbag / Rückhaltesysteme (sehr wahrscheinlich)';
  const plan = clearAllPlan([card('Klimaregelung', 1), card(airbag, 2, { read_only: true })]);
  assert.deepEqual(plan.names, ['Klimaregelung']);
  assert.deepEqual(plan.readOnly, [airbag]);
  assert.deepEqual(plan.safety, []);
  assert.equal(plan.faults, 1);
  assert.equal(clearSummary(run([res('Klimaregelung', true, null)]), plan),
    `Löschen fertig: 1 ok. ${airbag} übersprungen (nur lesend, nicht löschbar).`);
});

test('Loeschknopf nur bei Fehlern und nie bei Nur-Lese-Modulen', () => {
  assert.equal(clearable(card('Klimaregelung', 1)), true);
  assert.equal(clearable(card('Klimaregelung', 0)), false);
  assert.equal(clearable(card('ESP / ABS', 1, { safety: true })), true);
  assert.equal(clearable(card('Airbag', 1, { read_only: true })), false);
});

test('Abschlussmeldung nennt die uebersprungenen Module', () => {
  const skipped = { safety: ['ESP / ABS', 'Batterie (BMS)'] };
  assert.equal(clearSummary(run([res('A', true, null)]), skipped),
    'Löschen fertig: 1 ok. ESP / ABS und Batterie (BMS) übersprungen (sicherheitsrelevant), bitte einzeln löschen.');
  assert.equal(clearSummary(run([]), { safety: ['ESP / ABS'] }),
    'Nichts gelöscht. ESP / ABS übersprungen (sicherheitsrelevant), bitte einzeln löschen.');
  assert.equal(clearSummary(run([res('A', true, null), res('B', true, null)]), { safety: ['A', 'B', 'C'] }),
    'Löschen fertig: 2 ok. A, B und C übersprungen (sicherheitsrelevant), bitte einzeln löschen.');
  // Ohne Uebersprungene wie bisher.
  assert.equal(clearSummary(run([res('A', true, null), res('B', true, null)]), { safety: [] }),
    'Löschen fertig: 2 ok.');
});

test('Abschlussmeldung nennt, wo die Befunde liegen', () => {
  assert.equal(clearSummary(run([res('Klimaregelung', true)])),
    'Löschen fertig: 1 ok. Befund gespeichert: /daten/befunde/2026-09-26_08-39-14_Klimaregelung.json.');
  assert.equal(clearSummary(run([res('a', true, '/daten/befunde/a.json'), res('b', true, '/daten/befunde/b.json')])),
    'Löschen fertig: 2 ok. Befunde gespeichert in /daten/befunde.');
  // Windows-Pfade.
  const win = run([res('a', true, 'C:\\Daten\\befunde\\a.json'), res('b', true, 'C:\\Daten\\befunde\\b.json')]);
  assert.equal(clearSummary(win), 'Löschen fertig: 2 ok. Befunde gespeichert in C:\\Daten\\befunde.');
  // Nicht geloescht (neue Eintraege): kein Befund, also kein Hinweis darauf.
  assert.equal(clearSummary(run([{ ...res('SAM', false, null), message: 'SAM: Seit dem Auslesen steht mehr im Fehlerspeicher (B1088). Nichts gelöscht; die Karte zeigt jetzt den neuen Stand.' }])),
    'Löschen fertig: 0 ok, 1 fehlgeschlagen. SAM: Seit dem Auslesen steht mehr im Fehlerspeicher (B1088). Nichts gelöscht; die Karte zeigt jetzt den neuen Stand.');
});

// Texte der Loeschdialoge, wortgleich mit dem Plan (Sicherheitsrunde S2).
const STAGE1 = 'Fehlerspeicher von ESP / ABS löschen? Löschen behebt keinen Fehler. Besteht die Ursache '
  + 'fort, kommt der Eintrag wieder. Kilometerstand, Häufigkeit und Zeitangaben, die eine Werkstatt '
  + 'braucht, gehen verloren (vorher wird ein Befund gespeichert). Nur am eigenen Fahrzeug oder mit '
  + 'Zustimmung des Eigentümers.';
const STAGE2 = 'ESP / ABS ist sicherheitsrelevant. Einträge hier sollten in einer Fachwerkstatt geklärt '
  + 'werden, bevor sie gelöscht werden. Trotzdem löschen?';

test('Stufe 1: Rueckfrage vor jedem Loeschen, Wortlaut aus dem Plan', () => {
  const q = clearQuestion('ESP / ABS');
  assert.equal(`${q.title} ${q.body}`, STAGE1);
  assert.equal(q.title, 'Fehlerspeicher von ESP / ABS löschen?');
  assert.equal(q.confirm, 'Ja, löschen');
});

test('Stufe 2: eigene Rueckfrage bei sicherheitsrelevanten Modulen', () => {
  const q = safetyQuestion('ESP / ABS');
  assert.equal(`${q.title} ${q.body}`, STAGE2);
  assert.equal(q.confirm, 'Ja, trotzdem löschen');
});

test('Ablauf: Stufe 2 nur bei Sicherheitsmodulen, erst dann confirmSafety', () => {
  assert.deepEqual(afterYes('ask', false), { clear: true, confirmSafety: false });
  assert.deepEqual(afterYes('ask', true), { step: 'safety' });
  assert.deepEqual(afterYes('safety', true), { clear: true, confirmSafety: true });
});

test('Alle loeschen: Rueckfrage nennt die Module und die uebersprungenen', () => {
  const plan = { names: ['Klimaregelung', 'Schalthebel'], faults: 3, safety: ['ESP / ABS'],
    readOnly: ['Airbag / Rückhaltesysteme (sehr wahrscheinlich)'] };
  const q = clearAllQuestion(plan);
  assert.equal(q.title, 'Fehlerspeicher von Klimaregelung und Schalthebel löschen?');
  assert.ok(q.body.startsWith(clearQuestion('x').body), q.body);
  assert.ok(q.body.endsWith(' Übersprungen werden ESP / ABS (sicherheitsrelevant, bitte einzeln löschen) '
    + 'und Airbag / Rückhaltesysteme (sehr wahrscheinlich) (nur lesend).'), q.body);
  assert.equal(q.confirm, 'Ja, alle');
  const plain = clearAllQuestion({ names: ['Klimaregelung'], faults: 1, safety: [], readOnly: [] });
  assert.equal(plain.body, clearQuestion('x').body);
});

test('CAN-Write: kurze Rueckfrage, Schreibzugriff nur am stehenden Fahrzeug', () => {
  assert.match(CAN_WRITE_QUESTION.body, /Schreibzugriff/);
  assert.match(CAN_WRITE_QUESTION.body, /nur am stehenden Fahrzeug/i);
  assert.match(CAN_WRITE_QUESTION.body, /Nur-Lesen/);
  assert.equal(CAN_WRITE_QUESTION.confirm, 'Einschalten');
});

test('Dialogtexte ohne Gedankenstriche', () => {
  const plan = { names: ['A', 'B'], faults: 2, safety: ['C'], readOnly: ['D'] };
  for (const q of [clearQuestion('X'), safetyQuestion('X'), clearAllQuestion(plan), CAN_WRITE_QUESTION]) {
    for (const t of [q.title, q.body, q.confirm]) {
      assert.ok(!/[\u2013\u2014]/.test(t), t);
    }
  }
});

test('Doppelklick bestaetigt keine Rueckfrage, die erst sein erster Klick geoeffnet hat', () => {
  // Tastatur (Enter, Leertaste) und el.click(): detail 0, kein Druck auf den Knopf.
  assert.equal(confirmCounts(0, null), true);
  // Einfacher Klick, gedrueckt nach der Sperrzeit.
  assert.equal(confirmCounts(1, CONFIRM_ARM_MS), true);
  assert.equal(confirmCounts(1, 2000), true);
  // Klick ohne Druck auf diesen Knopf (z.B. Screenreader): zaehlt.
  assert.equal(confirmCounts(1, null), true);
  // Zweiter oder dritter Klick einer Serie: nie, auch lange nach dem Oeffnen.
  assert.equal(confirmCounts(2, 2000), false);
  assert.equal(confirmCounts(3, null), false);
  // Gedrueckt kurz nach dem Oeffnen: gehoert zu dem Klick, der den Dialog geoeffnet hat.
  assert.equal(confirmCounts(1, 120), false);
  assert.equal(confirmCounts(1, CONFIRM_ARM_MS - 1), false);
  assert.ok(CONFIRM_ARM_MS >= 400 && CONFIRM_ARM_MS <= 800, String(CONFIRM_ARM_MS));
});

test('Alle Fehler loeschen nennt Fehler und Module, Einzahl richtig', () => {
  const cards = [
    { name: 'A', faults: [1, 2], safety: false, read_only: false },
    { name: 'B', faults: [1], safety: false, read_only: false },
    { name: 'C', faults: [1, 2], safety: false, read_only: false },
    { name: 'D', faults: [1], safety: false, read_only: false },
    { name: 'ESP', faults: [1], safety: true, read_only: false },
    { name: 'Airbag', faults: [1], safety: false, read_only: true },
  ];
  // Uebersprungene Module zaehlen nicht mit.
  assert.equal(clearAllCount(clearAllPlan(cards)), '6 Fehler in 4 Modulen');
  assert.equal(clearAllCount(clearAllPlan(cards.slice(1, 2))), '1 Fehler in 1 Modul');
  assert.equal(clearAllCount(clearAllPlan(cards.slice(0, 1))), '2 Fehler in 1 Modul');
});

test('Hinweis auf den Loeschweg: Karte mit Fehlern, CAN-Write aus, nie beim Airbag', () => {
  assert.equal(CLEAR_HINT, 'Löschen: oben den Schalter CAN-Write einschalten.');
  const klima = { name: 'Klima', faults: [1], safety: false, read_only: false };
  const esp = { name: 'ESP', faults: [1], safety: true, read_only: false };
  const airbag = { name: 'Airbag', faults: [1], safety: false, read_only: true };
  const clean = { name: 'BMS', faults: [], safety: true, read_only: false };
  assert.deepEqual([klima, esp, airbag, clean].map(c => showClearHint(c, false)), [true, true, false, false]);
  // Mit CAN-Write steht dort der Loeschknopf, kein Hinweis.
  assert.deepEqual([klima, esp, airbag, clean].map(c => showClearHint(c, true)), [false, false, false, false]);
  assert.doesNotMatch(CLEAR_HINT, /[\u2013\u2014]/);
});
