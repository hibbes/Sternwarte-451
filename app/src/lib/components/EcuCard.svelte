<script lang="ts">
  import type { EcuReport } from '../types';
  import FaultRow from './FaultRow.svelte';
  import { visibleHint, hasStoredTimes, ecuIcon, TIMES_FOOTER, KWP_TIMES_OFF } from '../format';
  import { clearable, clearQuestion, safetyQuestion, afterYes, showClearHint, CLEAR_HINT, type ClearStep } from '../clear';
  import ConfirmDialog from './ConfirmDialog.svelte';
  // ovmsBusy: irgendwo läuft schon eine OVMS-Abfrage; keine zweite Sitzung parallel.
  let { ecu, onClear, onTimes, ovmsBusy = false }: {
    ecu: EcuReport;
    onClear?: (name: string, confirmSafety: boolean) => Promise<void>;
    onTimes?: (name: string) => Promise<void>;
    ovmsBusy?: boolean;
  } = $props();
  // Löschrückfrage: Stufe 1 für jedes Modul, Stufe 2 zusätzlich bei sicherheitsrelevanten.
  let step = $state<ClearStep>('idle');
  let busy = $state(false);
  // Ohne Löschen (CAN-Write aus) keine offene Rückfrage, auch nicht beim nächsten Einschalten.
  $effect(() => { if (!onClear) step = 'idle'; });
  // Zeitangaben nur bei UDS-Modulen. Bei KWP-Modulen liefen sie über den experimentellen
  // Mitschnitt; der ist vorübergehend aus (S7), der Knopf bleibt gesperrt und sagt warum.
  let readingTimes = $state(false);
  async function doTimes() {
    if (!onTimes || ecu.is_kwp) return;
    readingTimes = true;
    try {
      await onTimes(ecu.name);
    } finally {
      readingTimes = false;
    }
  }
  const timesOffId = `t${Math.random().toString(36).slice(2, 9)}`;
  function yes() {
    const next = afterYes(step, ecu.safety);
    if ('step' in next) { step = next.step; return; }
    step = 'idle';
    doClear(next.confirmSafety);
  }
  async function doClear(confirmSafety: boolean) {
    if (!onClear || ovmsBusy) return;
    busy = true;
    try {
      // confirmSafety nur nach Stufe 2; ohne lehnt das Backend Sicherheitsmodule ab.
      await onClear(ecu.name, confirmSafety);
    } finally {
      busy = false;
    }
  }
  function pill(s: EcuReport['state']) {
    switch (s.kind) {
      case 'Ok': return { cls: 'ok', txt: '✓ kein Fehler' };
      case 'Faults': return { cls: 'bad', txt: `${ecu.faults.length} Fehler` };
      case 'Asleep': return { cls: 'sleep', txt: 'schläft' };
      case 'NoResponse': return { cls: 'sleep', txt: 'keine Antwort' };
      case 'Nrc': return { cls: 'sleep', txt: `abgelehnt (${s.value})` };
      case 'Error': return { cls: 'sleep', txt: 'Fehler' };
    }
  }
  const p = $derived(pill(ecu.state));
  const hint = $derived(visibleHint(ecu));
</script>
<div class="ecu">
  <div class="head">
    <span class="ic">{ecuIcon(ecu.icon)}</span>
    <div><div class="nm">{ecu.name}</div><div class="addr">{ecu.address}</div></div>
    <span class="pill {p.cls}">{p.txt}</span>
  </div>
  {#if hint}<div class="hint">{hint}</div>{/if}
  {#if ecu.sensor_ids.length > 0}
    <div class="sensors" title="Reihenfolge der Einlernliste, nicht der Radposition">
      Eingelernte Sensoren: <span class="ids">{ecu.sensor_ids.join(' · ')}</span>
    </div>
  {/if}
  {#each ecu.faults as f}<FaultRow fault={f} />{/each}
  {#if hasStoredTimes(ecu)}<div class="tfoot">{TIMES_FOOTER}</div>{/if}
  {#if ecu.times_note}<div class="tnote">{ecu.times_note}</div>{/if}
  {#if onTimes && ecu.state.kind === 'Faults'}
    <div class="timesrow">
      {#if ecu.is_kwp}
        <button class="clr" disabled aria-describedby={timesOffId}>Zeitangaben lesen</button>
        <span class="off" id={timesOffId}>{KWP_TIMES_OFF}</span>
      {:else}
        <button class="clr" onclick={doTimes} disabled={ovmsBusy || busy || readingTimes}
          title="Kilometerstand und Häufigkeit je Fehler">
          Zeitangaben lesen
        </button>
      {/if}
    </div>
  {/if}
  {#if onClear && ecu.read_only && ecu.faults.length > 0}
    <div class="clearrow"><span class="ro">Nur lesend: Den Fehlerspeicher dieses Moduls löscht die App nicht.</span></div>
  {:else if onClear && clearable(ecu)}
    <div class="clearrow">
      <button class="clr" onclick={() => step = 'ask'} disabled={busy || ovmsBusy}>Fehler löschen</button>
      {#if ecu.safety}<span class="q">sicherheitsrelevant, mit zweiter Rückfrage</span>{/if}
    </div>
  {:else if showClearHint(ecu, onClear !== undefined)}
    <!-- Ohne Löschen (onClear fehlt genau dann, wenn CAN-Write aus ist): wo der Löschweg ist. -->
    <div class="clearrow"><span class="ro">{CLEAR_HINT}</span></div>
  {/if}
  <!-- Bestätigen ist gesperrt, solange eine andere OVMS-Abfrage läuft: nie zwei Sitzungen. -->
  {#if onClear && step === 'ask'}
    <ConfirmDialog question={clearQuestion(ecu.name)} danger disabled={busy || ovmsBusy}
      onConfirm={yes} onCancel={() => step = 'idle'} />
  {:else if onClear && step === 'safety'}
    <!-- Stufe 2 erscheint dort, wo Stufe 1 stand: "Abbrechen" liegt jetzt an der Stelle von
         "Ja, löschen", und ein Doppelklick zählt nicht (ConfirmDialog). -->
    <ConfirmDialog question={safetyQuestion(ecu.name)} danger disabled={busy || ovmsBusy} cancelAt="end"
      onConfirm={yes} onCancel={() => step = 'idle'} />
  {/if}
</div>
<style>
  .clearrow { margin-top: 10px; padding-top: 8px; border-top: 1px dashed var(--border); display: flex; gap: 8px; align-items: center; }
  .clearrow .q { font-size: 12px; color: var(--muted); font-weight: 700; }
  .clearrow .ro { font-size: 12px; color: var(--muted); font-weight: 600; }
  .clr { border: 1px solid var(--border); background: #f4f7fb; color: #45536e; border-radius: 8px; padding: 5px 10px; font-size: 12px; font-weight: 700; cursor: pointer; }
  .clr:disabled { opacity: 0.6; cursor: default; }
  .timesrow { margin-top: 10px; padding-top: 8px; border-top: 1px dashed var(--border); display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .timesrow .off { font-size: 12px; font-weight: 600; line-height: 1.4; color: var(--muted); }
  .tfoot { margin-top: 8px; font-size: 11px; color: var(--muted); }
  .tnote { margin-top: 8px; font-size: 12px; font-weight: 600; color: var(--warn); }
  .ecu { background: var(--card); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px 14px; box-shadow: var(--shadow); }
  .head { display: flex; align-items: center; gap: 10px; }
  .ic { width: 30px; height: 30px; border-radius: 9px; background: #f1f5fb; display: flex; align-items: center; justify-content: center; font-size: 16px; }
  .nm { font-weight: 700; font-size: 14px; } .addr { font-size: 11px; color: #9aa6ba; font-family: var(--mono); }
  .pill { margin-left: auto; font-size: 11px; font-weight: 700; padding: 3px 10px; border-radius: 20px; }
  .pill.ok { background: #e9f7ee; color: var(--ok); } .pill.bad { background: #fdeef0; color: var(--danger); }
  .pill.sleep { background: #eef1f6; color: #8a96ab; }
  .hint { margin: 6px 0 0 40px; font-size: 12px; font-weight: 600; color: var(--warn); }
  .sensors { margin: 6px 0 0 40px; font-size: 11.5px; color: var(--muted); }
  .sensors .ids { font-family: var(--mono); font-weight: 700; }
</style>
