<script lang="ts">
  import type { Fault } from '../types';
  import { timesText, timesTitle } from '../format';
  let { fault }: { fault: Fault } = $props();
  const rawStatus = $derived(fault.status_raw.toString(16).toUpperCase().padStart(2,'0'));
</script>
<div class="fault">
  <div class="code">
    {fault.display}
    {#if fault.oem_hex}<span class="oem" title="Schreibweise der Daimler-Werkstatttester">Daimler {fault.oem_hex}</span>{/if}
  </div>
  <div class="desc">{fault.description ?? 'Herstellerspezifisch, Klartext nur in Xentry.'}</div>
  {#if fault.times}
    <div class="times" class:none={fault.times.kind !== 'Stored'}
      title={fault.times.kind === 'Stored' ? timesTitle(fault.times.value) : undefined}>{timesText(fault.times)}</div>
  {/if}
  <div class="chips">
    {#if fault.is_kwp}
      <span class="chip kwp" title="KWP2000, Statusbits am Auto noch zu verifizieren">KWP</span>
      {#if fault.status_text}
        <span class="chip" class:warn={(fault.status_raw & 0x80) !== 0} title="Rohstatus {rawStatus}, gedeutet nach ISO 14230-3">{fault.status_text}</span>
      {/if}
      <span class="chip">Status {rawStatus}</span>
    {:else}
      {#if fault.status.confirmed}<span class="chip conf">bestätigt</span>{/if}
      {#if fault.status.pending}<span class="chip">sporadisch</span>{/if}
      {#if fault.status.warning_indicator}<span class="chip warn">Warnlampe an</span>{/if}
      <span class="chip">Fehlerart {fault.failure_type.toString(16).toUpperCase().padStart(2,'0')}</span>
    {/if}
  </div>
</div>
<style>
  .fault { border-top: 1px dashed var(--border); padding-top: 10px; margin-top: 10px; }
  .code { font-family: var(--mono); font-weight: 800; color: var(--code); font-size: 16px; }
  .oem { margin-left: 8px; font-size: 11px; font-weight: 700; color: var(--muted); }
  .desc { font-size: 12.5px; color: var(--muted); margin-top: 2px; }
  .times { font-size: 12px; margin-top: 4px; }
  .times.none { color: var(--muted); }
  .chips { margin-top: 5px; display: flex; gap: 6px; flex-wrap: wrap; }
  .chip { font-size: 10.5px; font-weight: 700; padding: 2px 8px; border-radius: 8px; background: #f1f5fb; color: #5a6b86; }
  .chip.warn { background: #fff5e6; color: var(--warn); } .chip.conf { background: #fdeef0; color: var(--danger); }
  .chip.kwp { background: #eef7f5; color: var(--muted); }
</style>
