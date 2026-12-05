// Die App heisst "Sternwarte 451ED": Kopfleiste, Fenstertitel, Produktname und der Befund
// nennen sie so. Der identifier bleibt, sonst laege die Konfiguration (conn.json,
// notice.json, vehicle.json) in einem neuen, leeren Ordner. Die Doku nennt das Projekt
// "Sternwarte-451" (wie Repo und NOTICE) und die App "Sternwarte 451ED". Laeuft mit: npm test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const app = new URL('../../', import.meta.url);
const read = rel => readFileSync(new URL(rel, app), 'utf8');
const NAME = 'Sternwarte 451ED';

test('Produktname und Fenstertitel', () => {
  const conf = JSON.parse(read('src-tauri/tauri.conf.json'));
  assert.equal(conf.productName, NAME);
  assert.deepEqual(conf.app.windows.map(w => w.title), [NAME]);
});

test('identifier unveraendert: Konfigurationsordner bleibt derselbe', () => {
  const conf = JSON.parse(read('src-tauri/tauri.conf.json'));
  assert.equal(conf.identifier, 'de.sternwarte451.fehlerspeicher');
});

test('Kopfleiste und Seitentitel', () => {
  assert.match(read('src/lib/components/ConnectionBar.svelte'), /<span class="title">Sternwarte 451ED<\/span>/);
  assert.match(read('src/app.html'), /<title>Sternwarte 451ED<\/title>/);
});

test('Befund nennt die App mit Version', () => {
  assert.match(read('src-tauri/src/commands.rs'), /"Sternwarte 451ED \{\}",\s*env!\("CARGO_PKG_VERSION"\)/);
});

test('Doku: Projekt "Sternwarte-451", App "Sternwarte 451ED", nie "Sternwarte 451" allein', () => {
  for (const rel of ['../README.md', 'README.md', '../NOTICE']) {
    const lines = read(rel).split('\n');
    const bad = lines.map((l, i) => [i + 1, l]).filter(([, l]) => /Sternwarte 451(?!ED)/.test(l));
    assert.deepEqual(bad.map(([n, l]) => `${rel}:${n}: ${l}`), []);
  }
});
