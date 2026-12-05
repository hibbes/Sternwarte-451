<script lang="ts">
  import type { TyreReport } from '../types';
  import { tyreStateText, rdksStateTone, tyreSourceText, wheelValue, tyreFrameTitle, TYRE_DISCLAIMER } from '../format';
  let { report }: { report: TyreReport } = $props();
</script>
<div class="tyre">
  <div class="head">
    <span class="ic">🛞</span>
    <div class="nm">Reifendruck</div>
    {#if !report.available}<span class="pill sleep">keine Antwort vom OVMS</span>{/if}
  </div>
  {#if report.available}
    <div class="state {rdksStateTone(report.state)}" title={tyreFrameTitle(report.frame)}>
      RDKS-Zustand: <b>{tyreStateText(report)}</b>
    </div>
    <div class="grid">
      {#each report.wheels as w}
        <div class="wheel {w.source === 'Current' ? 'cur' : 'old'} {w.warn ? 'warn' : ''}">
          <div class="top">
            <span class="lbl">{w.label}</span>
            <span class="val">{wheelValue(w)}</span>
          </div>
          <div class="src">{tyreSourceText(w.source)}</div>
        </div>
      {/each}
    </div>
  {/if}
  <!-- Immer, auch ohne Antwort vom OVMS (Sicherheitsrunde S5). -->
  <p class="disclaimer">{TYRE_DISCLAIMER}</p>
</div>
<style>
  .tyre { background: var(--card); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px 14px; box-shadow: var(--shadow); }
  .head { display: flex; align-items: center; gap: 10px; }
  .ic { width: 30px; height: 30px; border-radius: 9px; background: #f1f5fb; display: flex; align-items: center; justify-content: center; font-size: 16px; }
  .nm { font-weight: 700; font-size: 14px; }
  .pill { margin-left: auto; font-size: 11px; font-weight: 700; padding: 3px 10px; border-radius: 20px; background: #eef1f6; color: #8a96ab; }
  .state { margin: 8px 0 0 40px; font-size: 12px; font-weight: 600; cursor: help; width: fit-content; }
  .state.ok { color: var(--ok); } .state.bad { color: var(--danger); } .state.muted { color: var(--muted); }
  .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin-top: 10px; }
  .wheel { border: 1px solid var(--border); border-radius: 10px; padding: 8px 10px; }
  .wheel .top { display: flex; justify-content: space-between; align-items: baseline; gap: 8px; }
  .wheel .lbl { font-size: 12px; color: var(--muted); font-weight: 700; }
  .wheel .val { font-family: var(--mono); font-weight: 800; font-size: 15px; }
  .wheel .src { margin-top: 2px; font-size: 11px; color: var(--muted); }
  .wheel.cur .val { color: var(--ok); }
  .wheel.old .val { color: var(--muted); }
  .wheel.warn { background: #fdeef0; border-color: #f6cfd6; }
  .wheel.warn .val { color: var(--danger); }
  .disclaimer { margin: 10px 0 0; font-size: 11px; line-height: 1.4; color: var(--muted); }
</style>
