// Tests fuer die Farbtokens in theme.css: jedes Token gibt es genau einmal, und jede
// Oberflaeche benutzt nur Tokens, die es gibt (ein Tippfehler in var(--…) faellt sonst
// nirgends auf, der Wert ist dann einfach leer). Laufen mit: npm test
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';

const here = new URL('./', import.meta.url);
const theme = readFileSync(new URL('theme.css', here), 'utf8');

function definedTokens() {
  return [...theme.matchAll(/(--[\w-]+)\s*:/g)].map(m => m[1]);
}

function svelteFiles() {
  const dirs = [new URL('components/', here), new URL('../routes/', here)];
  return dirs.flatMap(d => readdirSync(d).filter(f => f.endsWith('.svelte')).map(f => new URL(f, d)));
}

test('Jedes Farbtoken ist in theme.css genau einmal definiert', () => {
  const names = definedTokens();
  const twice = names.filter((n, i) => names.indexOf(n) !== i);
  assert.deepEqual(twice, []);
});

test('Oberflaechen benutzen nur Tokens aus theme.css', () => {
  const known = new Set(definedTokens());
  for (const file of svelteFiles()) {
    const src = readFileSync(file, 'utf8');
    for (const [, name] of src.matchAll(/var\((--[\w-]+)/g)) {
      assert.ok(known.has(name), `${file.pathname.split('/').pop()}: ${name} fehlt in theme.css`);
    }
  }
});

// Je Token genau eine Rolle: nie zugleich Fläche (background, fill) und Schrift (color).
// Kippt ein Farbschema (etwa dunkel), kippen Flächen und Schrift gegenläufig; hängen beide
// an einem Token, lässt es sich nicht mehr umschalten. In der hellen Fassung dürfen zwei
// Tokens denselben Wert haben, deshalb fällt der Fehler dort nie von selbst auf.
test('Kein Farbtoken ist zugleich Flaeche und Schrift', () => {
  const roles = new Map();
  const add = (name, role, file) => {
    if (!roles.has(name)) roles.set(name, new Map());
    roles.get(name).set(role, file);
  };
  for (const file of svelteFiles()) {
    const src = readFileSync(file, 'utf8');
    const short = file.pathname.split('/').pop();
    // "border-color" oder "background-color" beginnen nicht mit "color" (davor steht "-").
    for (const [, prop, name] of src.matchAll(/(?<![\w-])(background(?:-color)?|fill|color)\s*:[^;}"]*?var\((--[\w-]+)\)/g)) {
      add(name, prop === 'color' ? 'Schrift' : 'Fläche', short);
    }
  }
  const both = [...roles].filter(([, r]) => r.size > 1)
    .map(([name, r]) => `${name}: ${[...r].map(([role, f]) => `${role} in ${f}`).join(', ')}`);
  assert.deepEqual(both, []);
});
