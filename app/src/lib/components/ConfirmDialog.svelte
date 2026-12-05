<script lang="ts">
  // Rückfrage im Fenster (kein nativer Dialog). "Abbrechen" hat beim Öffnen den Fokus, Escape
  // bricht ab, Tab bleibt im Dialog, und beim Schließen geht der Fokus zurück, woher er kam.
  // Bestätigen zählt nur mit einem Klick, der zu diesem Dialog gehört (confirmCounts): nicht
  // der zweite Klick eines Doppelklicks, nicht ein Druck kurz nach dem Öffnen.
  import { onMount } from 'svelte';
  import { confirmCounts, type Question } from '../clear';
  let { question, danger = false, disabled = false, cancelAt = 'start', onConfirm, onCancel }: {
    question: Question;
    /** Bestätigen löscht etwas: roter Knopf. */
    danger?: boolean;
    /** Bestätigen gesperrt, z.B. solange eine andere OVMS-Abfrage läuft. */
    disabled?: boolean;
    /** Wo "Abbrechen" steht: vorn (üblich) oder hinten, an der Stelle, an der in der
     *  vorigen Rückfrage der Bestätigungsknopf lag (Stufe 2). */
    cancelAt?: 'start' | 'end';
    onConfirm: () => void;
    onCancel: () => void;
  } = $props();
  const id = `q${Math.random().toString(36).slice(2, 9)}`;
  let box: HTMLDivElement;
  let cancel: HTMLButtonElement;
  let openedAt = 0;
  let pressedAt: number | null = null;
  onMount(() => {
    openedAt = performance.now();
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    cancel.focus();
    return () => { if (opener?.isConnected) opener.focus(); };
  });
  function confirm(e: MouseEvent) {
    const pressed = pressedAt === null ? null : pressedAt - openedAt;
    pressedAt = null;
    if (confirmCounts(e.detail, pressed)) onConfirm();
  }
  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape') { e.preventDefault(); onCancel(); return; }
    if (e.key !== 'Tab') return;
    const buttons = [...box.querySelectorAll<HTMLButtonElement>('button:not([disabled])')];
    if (buttons.length === 0) return;
    const first = buttons[0], last = buttons[buttons.length - 1];
    const inside = box.contains(document.activeElement);
    if (e.shiftKey && (!inside || document.activeElement === first)) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && (!inside || document.activeElement === last)) { e.preventDefault(); first.focus(); }
  }
</script>
<svelte:window onkeydown={keydown} />
<div class="backdrop">
  <div class="dialog" bind:this={box} role="alertdialog" aria-modal="true"
    aria-labelledby="{id}-t" aria-describedby="{id}-d">
    <h3 id="{id}-t">{question.title}</h3>
    <p id="{id}-d">{question.body}</p>
    <div class="row">
      {#if cancelAt === 'end'}
        <button type="button" class="btn {danger ? 'd' : 'p'}" onpointerdown={() => pressedAt = performance.now()}
          onclick={confirm} {disabled}>{question.confirm}</button>
      {/if}
      <button type="button" class="btn s" bind:this={cancel} onclick={onCancel}>Abbrechen</button>
      {#if cancelAt === 'start'}
        <button type="button" class="btn {danger ? 'd' : 'p'}" onpointerdown={() => pressedAt = performance.now()}
          onclick={confirm} {disabled}>{question.confirm}</button>
      {/if}
    </div>
  </div>
</div>
<style>
  .backdrop { position: fixed; inset: 0; z-index: 10; background: #1b2a4a55; display: flex; align-items: center; justify-content: center; padding: 16px; }
  .dialog { background: var(--card); border-radius: var(--radius); padding: 20px; width: 420px; max-width: 100%; box-shadow: var(--shadow); }
  h3 { margin: 0 0 8px; font-size: 15px; }
  p { margin: 0; font-size: 13px; line-height: 1.5; color: var(--muted); }
  .row { display: flex; gap: 10px; justify-content: flex-end; margin-top: 16px; flex-wrap: wrap; }
  .btn { border: none; border-radius: 10px; padding: 9px 14px; font-weight: 700; font-size: 13px; cursor: pointer; }
  .btn:disabled { opacity: 0.6; cursor: default; }
  .btn.s { background: #eaf0f8; color: #38455c; }
  .btn.p { background: var(--accent-area); color: #fff; }
  .btn.d { background: #fdeef0; color: var(--danger); }
</style>
