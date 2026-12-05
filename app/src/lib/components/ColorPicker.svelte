<script lang="ts">
  // Freier Farbwähler im Fenster (kein nativer Dialog): Farbton, Sättigung und Helligkeit
  // als Schieber, dazu die Farbe als #rrggbb zum Eintippen. Während des Schiebens zieht die
  // Vorschau mit (onInput), gespeichert wird beim Loslassen des Schiebers oder sobald ein
  // vollständiger Farbwert dasteht (onCommit).
  import { untrack } from 'svelte';
  import { hexToHsl, hslToHex, isHexColor } from '../vehicle';

  let { value, onInput, onCommit }:
    { value: string; onInput: (hex: string) => void; onCommit: (hex: string) => void } = $props();

  const uid = $props.id();
  // Startwert beim Öffnen; danach ändert nur dieser Wähler die Farbe.
  const first = untrack(() => hexToHsl(value));
  let h = $state(first.h), s = $state(first.s), l = $state(first.l);
  let typed = $state(untrack(() => value));
  let wrong = $state(false);
  const hex = $derived(hslToHex(h, s, l));

  function slide(e: Event, set: (x: number) => void) {
    set(Number((e.currentTarget as HTMLInputElement).value));
    typed = hex; wrong = false;
    onInput(hex);
  }
  // Ein vollständiger Farbwert gilt sofort und wird gespeichert, auch wenn der Dialog danach
  // ohne Verlassen des Felds geschlossen wird. Unvollständiges meldet erst das Verlassen.
  function type() {
    if (!isHexColor(typed)) return;
    const v = typed.toLowerCase();
    ({ h, s, l } = hexToHsl(v));
    wrong = false;
    onCommit(v);
  }
  function typeDone() {
    if (!isHexColor(typed)) { wrong = true; return; }
    typed = typed.toLowerCase();
  }
  const tracks = $derived({
    h: `linear-gradient(90deg, ${[0, 60, 120, 180, 240, 300, 360].map(x => `hsl(${x} ${s}% ${l}%)`).join(', ')})`,
    s: `linear-gradient(90deg, hsl(${h} 0% ${l}%), hsl(${h} 100% ${l}%))`,
    l: `linear-gradient(90deg, hsl(${h} ${s}% 0%), hsl(${h} ${s}% 50%), hsl(${h} ${s}% 100%))`,
  });
</script>

<div class="picker">
  <label class="row">
    <span>Farbton</span>
    <input type="range" min="0" max="360" step="1" value={h} style:background={tracks.h}
      oninput={e => slide(e, x => h = x)} onchange={() => onCommit(hex)} />
  </label>
  <label class="row">
    <span>Sättigung</span>
    <input type="range" min="0" max="100" step="1" value={s} style:background={tracks.s}
      oninput={e => slide(e, x => s = x)} onchange={() => onCommit(hex)} />
  </label>
  <label class="row">
    <span>Helligkeit</span>
    <input type="range" min="0" max="100" step="1" value={l} style:background={tracks.l}
      oninput={e => slide(e, x => l = x)} onchange={() => onCommit(hex)} />
  </label>
  <label class="row">
    <span>Farbwert</span>
    <input type="text" class="hex" bind:value={typed} oninput={type} onchange={typeDone}
      spellcheck="false" autocomplete="off" maxlength="7" aria-invalid={wrong}
      aria-describedby={wrong ? `${uid}-wrong` : undefined} />
  </label>
  {#if wrong}<p class="wrong" id="{uid}-wrong">Farbwert als #rrggbb eingeben, etwa #c8102e.</p>{/if}
</div>

<style>
  .picker { display: grid; gap: 8px; margin-top: 10px; padding: 12px; border-radius: 10px; background: var(--bg); }
  .row { display: grid; grid-template-columns: 76px 1fr; align-items: center; gap: 10px; font-size: 12px; font-weight: 600; color: var(--muted); }
  input[type=range] {
    -webkit-appearance: none; appearance: none; width: 100%; height: 12px; margin: 0;
    border-radius: 6px; cursor: pointer; box-shadow: inset 0 0 0 1px #1b2a4a1f;
  }
  input[type=range]::-webkit-slider-thumb {
    -webkit-appearance: none; appearance: none; width: 18px; height: 18px; border-radius: 50%;
    background: var(--card); border: 2px solid var(--text); box-shadow: var(--shadow);
  }
  input[type=range]:focus-visible { outline: 2px solid var(--accent); outline-offset: 3px; }
  .hex { width: 110px; padding: 6px 8px; border: 1px solid var(--border); border-radius: 8px; font-family: var(--mono); font-size: 13px; }
  .hex[aria-invalid=true] { border-color: var(--danger); }
  .wrong { margin: 0; font-size: 12px; color: var(--danger); }
</style>
