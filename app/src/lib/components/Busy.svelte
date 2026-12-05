<script lang="ts">
  // Ladeanzeige während einer OVMS-Abfrage: der eigene smart (SmartCar, in den Farben aus
  // den Einstellungen) fährt auf der Stelle, die Räder drehen sich, die Fahrbahnmarkierung
  // zieht vorbei. Daneben steht, was gerade läuft, und wie lange schon. Bei reduzierter
  // Bewegung steht das Auto still, nur der Zähler läuft.
  import { onMount } from 'svelte';
  import { formatElapsed } from '../busy';
  import { vehicle } from '../stores';
  import SmartCar from './SmartCar.svelte';

  let { text }: { text: string } = $props();

  const start = Date.now();
  let now = $state(start);
  onMount(() => {
    const id = setInterval(() => { now = Date.now(); }, 250);
    return () => clearInterval(id);
  });
  const elapsed = $derived(formatElapsed(now - start));
</script>

<!-- Nur fürs Auge: die Ansage für Screenreader macht die dauerhafte Live-Region der Seite. -->
<div class="busy" aria-hidden="true">
  <span class="scene"><SmartCar vehicle={$vehicle} moving /></span>
  <span class="words">
    <span class="label">{text}</span>
    <span class="secs" aria-hidden="true">{elapsed}</span>
  </span>
</div>

<style>
  /* Schwebt oben mittig über der Kopfleiste (dort ist bei breitem Fenster Platz) und
     schiebt deshalb nichts im Layout. Bei schmalem Fenster unten, siehe +page.svelte. */
  .busy {
    position: fixed; z-index: 20; top: 5px; left: 0; right: 0; margin: 0 auto;
    width: max-content; max-width: calc(100vw - 32px); height: 52px;
    display: flex; align-items: center; gap: 12px; padding: 4px 18px 4px 10px;
    background: var(--card); border: 1px solid var(--border); border-radius: 25px;
    box-shadow: var(--shadow); animation: appear 160ms ease-out;
  }
  @media (max-width: 1100px) { .busy { top: auto; bottom: 16px; } }
  /* Szene der Zeichnung 450 x 194 (SmartCar, fahrend), 44 hoch wie bisher. */
  .scene { flex: 0 0 auto; height: 44px; width: calc(44px * 450 / 194); }
  /* Zähler unter dem Text: er ändert so nie die Breite, die Kapsel bleibt ruhig stehen. */
  .words { display: flex; flex-direction: column; gap: 1px; min-width: 0; }
  .label { font-size: 13px; font-weight: 700; color: var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .secs { font-size: 12px; font-weight: 600; color: var(--muted); font-variant-numeric: tabular-nums; white-space: nowrap; }

  @keyframes appear { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .busy { animation: none; } }
</style>
