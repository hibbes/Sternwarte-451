<script lang="ts">
  // Einmaliger Starthinweis im Fenster (kein nativer Dialog), vor dem ersten
  // Verbindungsaufbau. Der Text ist lang: Beim Öffnen hat die Überschrift den Fokus, keiner
  // der Knöpfe ist vorgewählt. Tab bleibt im Dialog. Escape ist keine Antwort, der Hinweis
  // endet nur mit "Beenden" oder "Verstanden".
  import { onMount } from 'svelte';
  import { NOTICE } from '../notice';
  let { onAck, onQuit }: { onAck: () => void; onQuit: () => void } = $props();
  let box: HTMLDivElement;
  let heading: HTMLHeadingElement;
  onMount(() => heading.focus());
  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape') { e.preventDefault(); return; }
    if (e.key !== 'Tab') return;
    const buttons = [...box.querySelectorAll<HTMLButtonElement>('button:not([disabled])')];
    if (buttons.length === 0) return;
    const first = buttons[0], last = buttons[buttons.length - 1];
    const onButton = buttons.includes(document.activeElement as HTMLButtonElement);
    if (e.shiftKey && (!onButton || document.activeElement === first)) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && (!onButton || document.activeElement === last)) { e.preventDefault(); first.focus(); }
  }
</script>
<svelte:window onkeydown={keydown} />
<div class="backdrop">
  <div class="dialog" bind:this={box} role="alertdialog" aria-modal="true"
    aria-labelledby="notice-t" aria-describedby="notice-d">
    <h2 id="notice-t" tabindex="-1" bind:this={heading}>{NOTICE.title}</h2>
    <div id="notice-d">
      <p>{NOTICE.intro}</p>
      <ul>
        {#each NOTICE.items as item}
          <li>{#if item.lead}<b>{item.lead}</b>{/if}{item.text}</li>
        {/each}
      </ul>
      <p>{NOTICE.footer}</p>
    </div>
    <div class="row">
      <button type="button" class="btn s" onclick={onQuit}>Beenden</button>
      <button type="button" class="btn p" onclick={onAck}>Verstanden</button>
    </div>
  </div>
</div>
<style>
  .backdrop { position: fixed; inset: 0; z-index: 20; background: #1b2a4a55; display: flex; align-items: center; justify-content: center; padding: 16px; }
  .dialog { background: var(--card); border-radius: var(--radius); padding: 20px 22px; width: 560px; max-width: 100%; max-height: 100%; overflow-y: auto; box-shadow: var(--shadow); }
  h2 { margin: 0 0 10px; font-size: 17px; outline: none; }
  p { margin: 0 0 10px; font-size: 13px; line-height: 1.5; }
  ul { margin: 0 0 10px; padding-left: 20px; font-size: 13px; line-height: 1.5; }
  li { margin-bottom: 6px; }
  .row { display: flex; gap: 10px; justify-content: flex-end; margin-top: 16px; flex-wrap: wrap; }
  .btn { border: none; border-radius: 10px; padding: 9px 14px; font-weight: 700; font-size: 13px; cursor: pointer; }
  .btn.s { background: #eaf0f8; color: #38455c; }
  .btn.p { background: var(--accent-area); color: #fff; }
</style>
