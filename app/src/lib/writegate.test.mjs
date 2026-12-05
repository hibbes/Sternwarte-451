// Der Schalter CAN-Write steht bei jedem Start auf Nur-Lesen: nichts darf ihn speichern
// (Sicherheitsrunde S2). Prueft die Quellen, weil ein gespeicherter Schalter sonst erst am
// Auto auffiele. Laeuft mit: npm test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { canWriteToggle } from './clear.ts';

const src = fileURLToPath(new URL('../', import.meta.url));
const read = rel => readFileSync(join(src, rel), 'utf8');

function sources(dir) {
  return readdirSync(dir).flatMap(name => {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) return sources(p);
    return /\.(ts|svelte|js)$/.test(name) && !name.includes('.test.') ? [p] : [];
  });
}

test('Keine Browser-Speicher in der Oberflaeche', () => {
  for (const file of sources(src)) {
    const text = readFileSync(file, 'utf8');
    assert.doesNotMatch(text, /localStorage|sessionStorage|indexedDB|document\.cookie/, file);
  }
});

test('CAN-Write startet auf Nur-Lesen', () => {
  assert.match(read('routes/+page.svelte'), /let canWrite = \$state\(false\);/);
});

test('conn.json enthaelt nur Host und Passwort, keinen Schalter', () => {
  assert.match(read('lib/stores.ts'), /invoke\('save_config', \{ host, password \}\)/);
  const cfg = readFileSync(join(src, '../src-tauri/src/config.rs'), 'utf8');
  assert.match(cfg, /pub struct ConnCfg \{\s*pub host: String,\s*pub password: String,\s*\}/);
});

test('Kippschalter: zugaenglicher Schalter, Beschriftung links Nur-Lesen, rechts CAN-Write', () => {
  const page = read('routes/+page.svelte');
  // Ein Knopf mit Rolle switch: per Tastatur bedienbar (Leertaste, Enter), Zustand in aria-checked.
  const sw = page.match(/<button[^>]*role="switch"[^>]*>([\s\S]*?)<\/button>/);
  assert.ok(sw, 'kein Schalter mit role="switch"');
  assert.match(sw[0], /aria-checked=\{canWrite\}/);
  assert.match(sw[0], /onclick=\{toggleCanWrite\}/);
  assert.match(sw[1], /Nur-Lesen[\s\S]*class="track"[\s\S]*CAN-Write/);
  // Die alte Checkbox ist weg.
  assert.doesNotMatch(page, /type="checkbox"/);
});

test('Kippschalter: Einschalten fragt nach, Ausschalten sofort', () => {
  assert.equal(canWriteToggle(false), 'ask');
  assert.equal(canWriteToggle(true), 'off');
  const page = read('routes/+page.svelte');
  assert.match(page, /if \(canWriteToggle\(canWrite\) === 'ask'\) askCanWrite = true;/);
  // Eingeschaltet wird nur in der Bestaetigung der Rueckfrage CAN_WRITE_QUESTION.
  assert.equal(page.match(/canWrite = true/g)?.length, 1);
  assert.match(page, /question=\{CAN_WRITE_QUESTION\}\s*onConfirm=\{\(\) => \{ canWrite = true;/);
});

test('Host ohne Voreinstellung: kein Name aus einem echten Netz im Code', () => {
  assert.match(read('lib/stores.ts'), /writable<Conn>\(\{ host: '',/);
  assert.match(read('routes/+page.svelte'), /\$state<Conn>\(\{ host: '',/);
  assert.match(read('lib/components/SettingsDialog.svelte'), /host = '' \} = \$props\(\)/);
});
