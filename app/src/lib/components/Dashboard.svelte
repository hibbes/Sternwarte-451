<script lang="ts">
  // Dashboard unter Verbindungsleiste und Sprechblase: Ladestand, Gesundheit (SOH) und
  // Gesamtkilometer als Kacheln, wie frisch sie sind, der Knopf "Aktualisieren" (eine
  // Status-Sitzung, nur Metriken) und, mit CAN-Write, "Alle Fehler löschen". Ohne Wert steht
  // "kein Wert" (dashTiles), nie ein Strich. Brachte die letzte Status-Sitzung keine Antwort,
  // sagt eine Zeile, warum (dashNote); die Zeile von ssh steht in ihrem Tooltip.
  import type { StatusReport } from '../types';
  import { dashNote, dashTiles, SOH_DASH_HINT } from '../status';
  import { clearAllCount, type ClearAllPlan } from '../clear';
  let { status, stale = false, canWrite = false, plan, busy = false, onRefresh, onClearAll }: {
    status: StatusReport | null;
    /** Die jüngste Sitzung brachte keine Antwort (Leiste nicht verbunden): Werte einer
     *  früheren Sitzung stehen als älterer Stand da. */
    stale?: boolean;
    canWrite?: boolean;
    /** Plan für "Alle Fehler löschen" (clearAllPlan der Karten). */
    plan: ClearAllPlan;
    /** Irgendeine OVMS-Abfrage läuft: beide Knöpfe gesperrt (nie zwei Sitzungen). */
    busy?: boolean;
    onRefresh: () => void;
    /** Öffnet die Rückfrage (clearAllQuestion) auf der Seite. */
    onClearAll: () => void;
  } = $props();
  const t = $derived(dashTiles(status, stale));
  const note = $derived(dashNote(status));
  const showClearAll = $derived(canWrite && plan.names.length > 0);
</script>
<section class="dash" aria-label="Fahrzeugstatus">
  <div class="tiles">
    <div class="tile">
      <div class="lbl">Ladestand</div>
      <div class="val">{t.soc}</div>
      <!-- Füllstand nur fürs Auge, die Zahl steht darüber. -->
      {#if t.socMeter !== null}<div class="meter" aria-hidden="true"><span style:width="{t.socMeter}%"></span></div>{/if}
      <div class="sub">{t.realSoc}</div>
    </div>
    <div class="tile">
      <div class="lbl">Gesundheit (SOH)</div>
      <div class="val">{t.soh}</div>
      {#if t.sohMeter !== null}<div class="meter" aria-hidden="true"><span style:width="{t.sohMeter}%"></span></div>{/if}
      <div class="sub">{SOH_DASH_HINT}</div>
    </div>
    <div class="tile">
      <div class="lbl">Gesamtkilometer</div>
      <div class="val">{t.km}</div>
    </div>
  </div>
  <div class="foot">
    {#if t.fresh}<span class="fresh" class:live={status?.live === true && !stale}>{t.fresh}</span>{/if}
    {#if note}<span class="note" title={status?.error?.detail || undefined}>{note}</span>{/if}
    <!-- Fester Knopftext: was gerade läuft, zeigt die Ladeanzeige ("Lese Fahrzeugstatus …"). -->
    <button type="button" class="ref" onclick={onRefresh} disabled={busy}>Aktualisieren</button>
  </div>
  {#if showClearAll}
    <div class="clearall">
      <button type="button" class="btn d" onclick={onClearAll} disabled={busy}>Alle Fehler löschen</button>
      <span class="q">{clearAllCount(plan)}</span>
    </div>
  {/if}
</section>
<style>
  .dash { margin: 14px 18px 0; background: var(--card); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px 14px; box-shadow: var(--shadow); }
  .tiles { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: 8px; }
  .tile { border: 1px solid var(--border); border-radius: 10px; padding: 8px 10px; min-width: 0; }
  .lbl { font-size: 12px; color: var(--muted); font-weight: 700; }
  /* Einzelne Kennzahl: proportionale Ziffern, gleiche Schrift wie der Rest. */
  .val { margin-top: 2px; font-weight: 700; font-size: 22px; line-height: 1.25; }
  .sub { margin-top: 4px; font-size: 11px; line-height: 1.4; color: var(--muted); }
  /* Füllstand: Akzent auf einer hellen Stufe derselben Farbe, runde Enden. */
  .meter { margin-top: 6px; height: 4px; border-radius: 2px; background: #d6f1ee; overflow: hidden; }
  .meter span { display: block; height: 100%; border-radius: 2px; background: var(--accent-area); }
  .foot { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin-top: 8px; }
  .fresh { font-size: 12px; font-weight: 600; color: var(--muted); }
  .fresh.live { color: var(--ok); }
  .note { font-size: 12px; font-weight: 600; color: var(--warn); min-width: 0; overflow-wrap: anywhere; }
  .ref { margin-left: auto; border: 1px solid var(--border); background: #f4f7fb; color: #45536e; border-radius: 8px; padding: 5px 10px; font-size: 12px; font-weight: 700; cursor: pointer; }
  .ref:disabled { opacity: 0.6; cursor: default; }
  .clearall { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin-top: 10px; padding-top: 10px; border-top: 1px dashed var(--border); }
  .btn { border: none; border-radius: 10px; padding: 9px 14px; font-weight: 700; font-size: 13px; cursor: pointer; }
  .btn.d { background: #fdeef0; color: var(--danger); }
  .btn:disabled { opacity: 0.6; cursor: default; }
  .q { font-size: 12px; font-weight: 600; color: var(--muted); }
</style>
