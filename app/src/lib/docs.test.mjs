// Tests fuer die Doku der Sicherheitsrunde (S8): Haftungsabschnitt im README auf Deutsch
// und darunter Englisch, Hinweis auf xse canwrite, keine "harmlos"-Aussagen. Laufen mit:
// npm test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const repo = new URL('../../../', import.meta.url);
const read = rel => readFileSync(new URL(rel, repo), 'utf8');
const readme = read('README.md');
const appReadme = read('app/README.md');

/** Abschnitt ab der Ueberschrift `## <title>` bis zur naechsten `## `-Ueberschrift, mit
 *  Zeilenumbruechen als einfachen Leerzeichen (Saetze brechen im Markdown um). */
function section(text, title) {
  const start = text.indexOf(`\n## ${title}\n`);
  assert.ok(start >= 0, `Abschnitt "${title}" fehlt`);
  const end = text.indexOf('\n## ', start + 1);
  return text.slice(start, end < 0 ? undefined : end).replace(/\s+/g, ' ');
}

test('README: Haftung und Sicherheit auf Deutsch, darunter Englisch', () => {
  const de = readme.indexOf('\n## Haftung und Sicherheit\n');
  const en = readme.indexOf('\n## Liability and safety\n');
  assert.ok(de >= 0 && en > de, 'erst der deutsche, dann der englische Abschnitt');
  // Der alte Abschnitt ist ersetzt, nicht verdoppelt.
  assert.doesNotMatch(readme, /\n## Sicherheit und Haftung\n/);
});

test('Deutscher Abschnitt: Vorlage mit aufgeloesten Platzhaltern', () => {
  const de = section(readme, 'Haftung und Sicherheit');
  for (const head of ['Was die Werkzeuge tun.', 'Experimentell, ohne Gewähr.', 'Nur am stehenden Fahrzeug.',
    'Fehlerspeicher löschen.', 'Reifendruck.', 'Hochvolt.', 'Veränderte Fassungen.', 'Haftung.', 'Marken.',
    'Lizenz.', 'Kontakt.']) {
    assert.ok(de.includes(`**${head}**`), `${head} fehlt`);
  }
  assert.match(de, /OVMS-Firmware 3\.3\.006/);
  assert.doesNotMatch(de, /[{}]/, 'Platzhalter in geschweiften Klammern');
  assert.doesNotMatch(de, /Impressum/);
  assert.match(de, /GitHub-Issue/);
  // Mareks Entscheidung: Sicherheitsmodule loeschbar, aber nur mit zweiter Rueckfrage;
  // den Airbag loescht die App nicht.
  assert.match(de, /ESP\/ABS/);
  assert.match(de, /zweiten, eigenen Rückfrage/);
  assert.match(de, /Airbag-Steuergeräts liest die App nur/);
  assert.match(de, /Maßgeblich bleibt die Warnlampe im Kombiinstrument/);
  // Akkuwerte (Karte "Hochvoltakku"): Herkunft, Schaetzung, Fachwerkstatt wie die Fusszeile.
  assert.match(de, /Reifendrücke und Akkuwerte können falsch sein/);
  assert.match(de, /Zellspannungen und Kapazitäten in der App meldet das Batteriesteuergerät über das OVMS; SOH und Kapazitäten sind Schätzungen/);
  assert.match(de, /Sie ersetzen keine Prüfung des Akkus in einer Fachwerkstatt mit Hochvolt-Qualifikation\./);
});

test('Englischer Abschnitt entspricht dem deutschen', () => {
  const en = section(readme, 'Liability and safety');
  for (const head of ['What the tools do.', 'Experimental, no warranty.', 'Stationary vehicle only.',
    'Clearing fault memory.', 'Tyre pressure.', 'High voltage.', 'Modified versions.', 'Liability.',
    'Trademarks.', 'License.', 'Contact.']) {
    assert.ok(en.includes(`**${head}**`), `${head} fehlt`);
  }
  assert.match(en, /OVMS firmware 3\.3\.006/);
  assert.doesNotMatch(en, /[{}]/);
  assert.doesNotMatch(en, /Impressum|Legal notice/);
  assert.match(en, /second, separate confirmation/);
  assert.match(en, /airbag control unit/);
  assert.match(en, /tyre pressures and battery values may be wrong/);
  assert.match(en, /cell voltages and capacities shown in the app are reported by the battery management system through the OVMS; SOH and capacities are estimates/);
  assert.match(en, /do not replace an inspection of the battery by a workshop qualified for high-voltage work\./);
});

test('Hinweis auf xse canwrite in README und app/README', () => {
  for (const [name, text] of [['README.md', section(readme, 'Haftung und Sicherheit')],
    ['README.md (en)', section(readme, 'Liability and safety')], ['app/README.md', appReadme]]) {
    assert.match(text, /`xse canwrite`/, name);
  }
  assert.match(appReadme, /config set xse canwrite yes/);
});

test('Keine "harmlos"-Aussagen in den READMEs und der UDS-Referenz', () => {
  for (const [name, text] of [['README.md', readme], ['app/README.md', appReadme],
    ['doc/uds_451.md', read('doc/uds_451.md')]]) {
    assert.doesNotMatch(text, /harmlos|harmless|folgenlos/i, name);
  }
});

test('Haftungsabschnitte ohne Gedankenstriche', () => {
  for (const title of ['Haftung und Sicherheit', 'Liability and safety']) {
    assert.doesNotMatch(section(readme, title), /[\u2013\u2014]/, title);
  }
});

test('Loeschen: Doku sagt, was der Code tut (eine Sitzung, auch fuer alle Module)', () => {
  const app = appReadme.replace(/\s+/g, ' ');
  // Frueher je Modul eine Anmeldung; clear_all schickt alle Module in EINE Sitzung.
  assert.doesNotMatch(app, /eine Sitzung je Modul/);
  assert.match(app, /Jeder Knopfdruck braucht genau eine Sitzung, auch "Alle Fehler löschen"/);
  assert.match(app, /`clear_all`/);
  // Vor dem Loeschen liest die Sitzung den Fehlerspeicher neu und loescht nur, was die Karte zeigt.
  assert.match(app, /Fehlerspeicher jedes Moduls neu lesen/);
  assert.match(app, /den die Karte nicht zeigt/);
  const ovms = section(readme, 'OVMS schonen');
  assert.match(ovms, /"Alle Fehler löschen": eine Sitzung für alle Module/);
});

test('app/README: "Zeitangaben lesen" steht beim Punkt ueber die Sitzungen', () => {
  const bullets = appReadme.split(/\n- /);
  const standstill = bullets.find(b => b.startsWith('**Löschen in einer Sitzung'));
  assert.ok(standstill, 'Punkt zum Loeschen fehlt');
  assert.doesNotMatch(standstill, /Zeitangaben lesen/);
  const sessions = bullets.find(b => b.startsWith('Nie mehrere SSH-Sitzungen parallel'));
  assert.match(sessions.replace(/\s+/g, ' '), /"Zeitangaben lesen" liest die Fehler nicht neu/);
  // Keine ueberlangen Zeilen in diesem Abschnitt (umgebrochen wie der Rest).
  for (const line of appReadme.split('\n')) assert.ok(line.length <= 100, line);
});

test('Haftungsabschnitt: Loeschsperre nur fuer die gesperrten Steuergeraete, nicht fuer Isolation', () => {
  const de = section(readme, 'Haftung und Sicherheit');
  const lockDe = de.split(/(?<=\.) /).find(x => /zweiten, eigenen Rückfrage/.test(x));
  assert.doesNotMatch(lockDe, /Isolation|Diese Steuergeräte/, lockDe);
  assert.match(de, /Isolation in anderen Steuergeräten, etwa im Ladegerät, löscht sie ohne diese Sperre/);
  const en = section(readme, 'Liability and safety');
  const lockEn = en.split(/(?<=\.) /).find(x => /second, separate confirmation/.test(x));
  assert.doesNotMatch(lockEn, /insulation|these control units/, lockEn);
  assert.match(en, /insulation faults in other control units, such as the charger, without this lock/);
});

test('app/README: Dashboard, ehrliche Anzeige, Kippschalter, Loeschweg, nss-mdns', () => {
  const app = appReadme.replace(/\s+/g, ' ');
  assert.match(app, /Ein Dashboard unter der Sprechblase zeigt Ladestand/);
  assert.match(app, /"Aktualisieren" im Dashboard liest sie neu/);
  // Verbindungstest ohne CAN-Senden (frueher 3E00 an das BMS).
  assert.match(app, /"Verbinden" prüft die Verbindung mit der Status-Sitzung des Dashboards: nur Metriken, kein CAN-Senden/);
  assert.match(app, /"Ich erreiche das OVMS nicht\."/);
  assert.match(app, /"OVMS nicht erreichbar: Name nicht auflösbar \(ovms\.local\)"/);
  assert.match(app, /Kippschalters "Nur-Lesen \/ CAN-Write"/);
  assert.match(app, /"Löschen: oben den Schalter CAN-Write einschalten\." \(der Airbag nicht, er ist nur lesend\)/);
  assert.match(app, /Unter Linux braucht die Namensauflösung von `\.local`-Namen \(etwa `ovms\.local`\) nss-mdns/);
  assert.match(app, /`vehicle_status`/);
  assert.doesNotMatch(appReadme, /[\u2013\u2014]/);
  assert.match(readme.replace(/\s+/g, ' '), /Ein Dashboard zeigt Ladestand, Gesundheit \(SOH\) und Gesamtkilometer/);
});
