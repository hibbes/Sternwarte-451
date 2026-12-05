<script lang="ts">
  import type { CellReport } from '../types';
  import {
    cellsPill, voltageMean, capacityMean, voltageRange, weakRanks, notableCells, notableParts,
    cellTone, rankWhy, weakLegend, weakWithAlertNote, alertText, cellDetails, cellDetailsText,
    barValues, hasMode, niceScale, tickLabel, barPath, chartSummary, statsSinceText, lastMeasText,
    decimal, orNone, formatVolt, formatMv, formatSignedMv, formatPercent, formatSignedPercent,
    formatAh, formatTemp, capacityDevPercent, voltageDev, CELLS_DISCLAIMER, SOH_HINT, ALERT_NOTE,
    type CellMode,
  } from '../cells';
  let { report }: { report: CellReport } = $props();

  const pill = $derived(cellsPill(report));
  const p = $derived(report.pack);
  const vAvg = $derived(voltageMean(report));
  const cAvg = $derived(capacityMean(report));
  const range = $derived(voltageRange(report));
  const ranks = $derived(weakRanks(report.cells));
  const notable = $derived(notableCells(report));
  const canV = $derived(hasMode(report, 'voltage'));
  const canC = $derived(hasMode(report, 'capacity'));
  // Gewählt ist Spannung; fehlt eine Größe ganz, zeigt das Diagramm die andere.
  let chosen = $state<CellMode>('voltage');
  const mode = $derived<CellMode>(
    chosen === 'capacity' ? (canC ? 'capacity' : 'voltage') : (canV ? 'voltage' : 'capacity'));
  const values = $derived(barValues(report, mode));
  const scale = $derived(niceScale(values));
  const summary = $derived(chartSummary(report, mode));
  const uid = `c${Math.random().toString(36).slice(2, 9)}`;

  // Diagramm in Pixeln der Kartenbreite (Schrift bleibt gleich groß, die Balken passen sich an).
  let width = $state(0);
  const W = $derived(width > 0 ? width : 640);
  const H = 150, TOP = 14, BOTTOM = 14, AXIS = 18, LEFT = 34, RIGHT = 4;
  const n = $derived(report.cells.length);
  const slot = $derived((W - LEFT - RIGHT) / Math.max(1, n));
  // Höchstens 24 px breit, 2 px Abstand zum Nachbarn.
  const barW = $derived(Math.max(1, Math.min(24, slot - 2)));
  function y(v: number): number {
    return TOP + ((scale.hi - v) / (scale.hi - scale.lo)) * (H - TOP - BOTTOM);
  }
  // Datenende eines Balkens, mindestens 1 px von der Nulllinie (sonst wäre die Zelle unsichtbar).
  function barEnd(v: number): number {
    const y0 = y(0), y1 = y(v);
    if (Math.abs(y1 - y0) >= 1) return y1;
    return v < 0 ? y0 + 1 : y0 - 1;
  }
  // Zellnummern unter der Achse: 1, jede zehnte und die letzte (eine Zehnerzahl zu nah an der
  // letzten entfällt).
  const xTicks = $derived.by(() => {
    if (!n) return [];
    const tens = Array.from({ length: Math.floor(n / 10) }, (_, k) => (k + 1) * 10).filter(t => t <= n - 5);
    return [...new Set([1, ...tens, n])];
  });
  // Zellnummern an den hervorgehobenen Balken, wichtigste zuerst; eine Nummer, die einer
  // schon gesetzten zu nahe käme, entfällt (Liste und Tooltip nennen sie trotzdem).
  const labels = $derived.by(() => {
    const out: { x: number; y: number; text: string; below: boolean }[] = [];
    for (const { cell } of notable) {
      const i = report.cells.indexOf(cell);
      const v = values[i];
      if (v === null || v === undefined) continue;
      const x = LEFT + (i + 0.5) * slot;
      const below = v < 0;
      if (out.some(l => l.below === below && Math.abs(l.x - x) < 16)) continue;
      out.push({ x, y: below ? barEnd(v) + 11 : barEnd(v) - 4, text: String(cell.index), below });
    }
    return out;
  });
  const tones = $derived(new Set(report.cells.map(c => cellTone(c, ranks.get(c.index)))));
  const weakLabel = $derived(weakLegend(report.cells));
  const weakNote = $derived(weakWithAlertNote(report.cells));
  const lastMeas = $derived(lastMeasText(p.last_meas_days, report.live));
  const unit = $derived(mode === 'voltage' ? 'mV' : '%');
  const chartTitle = $derived(mode === 'voltage'
    ? `Abweichung vom Packmittel (${orNone(vAvg, formatVolt)}) in mV`
    : `Abweichung von der mittleren Kapazität (${orNone(cAvg, formatAh)}) in %`);

  // Tooltip: Zeiger über einer Spalte, oder Zellwähler (Pfeiltasten) im Fokus.
  let svgEl = $state<SVGSVGElement | null>(null);
  let hover = $state<number | null>(null);
  let pick = $state(1);
  let focused = $state(false);
  function move(e: PointerEvent) {
    if (!svgEl) return;
    const i = Math.floor((e.clientX - svgEl.getBoundingClientRect().left - LEFT) / slot);
    hover = i >= 0 && i < n ? i : null;
  }
  const shown = $derived(hover ?? (focused && pick >= 1 && pick <= n ? pick - 1 : null));
  const tip = $derived.by(() => {
    if (shown === null) return null;
    const cell = report.cells[shown];
    const x = LEFT + (shown + 0.5) * slot;
    // Rechts vom Balken, in der rechten Hälfte links davon: die Zelle bleibt sichtbar.
    const side = x < W / 2 ? `left:${x + 12}px` : `right:${W - x + 12}px`;
    return { cell, side, rows: cellDetails(cell, report, ranks.get(cell.index)) };
  });
  const pickText = $derived.by(() => {
    const cell = report.cells[pick - 1];
    return cell ? cellDetailsText(cell, report, ranks.get(cell.index)) : '';
  });

  let tableOpen = $state(false);
</script>
<div class="cells">
  <div class="head">
    <span class="ic">🔋</span>
    <div class="nm">Hochvoltakku</div>
    <span class="pill {pill.cls}">{pill.txt}</span>
  </div>
  {#if report.available}
    <div class="stats">
      <div class="stat">
        <div class="lbl">Ladestand (Anzeige)</div>
        <div class="val">{orNone(p.soc, formatPercent)}</div>
        <div class="sub">echter Ladestand {orNone(p.real_soc, formatPercent)}</div>
      </div>
      <div class="stat">
        <div class="lbl">Gesundheit (SOH)</div>
        <div class="val">{orNone(p.soh, formatPercent)}</div>
        <div class="sub">{SOH_HINT}</div>
      </div>
      <div class="stat">
        <div class="lbl">Zellspannung (Mittel)</div>
        <div class="val">{orNone(vAvg, formatVolt)}</div>
        <!-- Tiefste und höchste Zelle der letzten Messung (v.b.p.voltage.min/max). Die Tiefst-
             und Höchstwerte je Zelle seit dem Neustart stehen in Tooltip und Tabelle. -->
        {#if range}
          <div class="sub">zuletzt gemessen: tiefste {formatVolt(range.min)}{range.minCell ? ` (Zelle ${range.minCell})` : ''},
            höchste {formatVolt(range.max)}{range.maxCell ? ` (Zelle ${range.maxCell})` : ''}</div>
          <div class="sub">Spreizung {formatMv(range.spread)}</div>
        {:else}
          <div class="sub">tiefste und höchste Zelle: kein Wert</div>
        {/if}
      </div>
      <div class="stat">
        <div class="lbl">Temperatur</div>
        <div class="val">
          {#if p.temp_min !== null && p.temp_max !== null}{decimal(p.temp_min, 1)} bis {formatTemp(p.temp_max)}{:else}kein Wert{/if}
        </div>
        <div class="sub">zuletzt gemessen, Mittel {orNone(p.temp_avg, formatTemp)}</div>
      </div>
      <div class="stat">
        <div class="lbl">Kapazität je Zelle (Mittel)</div>
        <div class="val">{orNone(cAvg, formatAh)}</div>
        <div class="sub">Schätzung des BMS</div>
      </div>
      <div class="stat">
        <div class="lbl">Letzte Kapazitätsmessung</div>
        <div class="val">{lastMeas.when}{#if lastMeas.qual}{' '}<span class="qual">{lastMeas.qual}</span>{/if}</div>
        <div class="sub">Güte der Schätzung {orNone(p.capacity_quality, q => `${decimal(q, 2)} von 1`)}</div>
      </div>
    </div>

    {#if canV || canC}
      <div class="chead">
        <div class="ct">{chartTitle}</div>
        <div class="seg" role="radiogroup" aria-label="Diagramm zeigt">
          <label><input type="radio" name="{uid}-mode" checked={mode === 'voltage'} disabled={!canV}
            onchange={() => chosen = 'voltage'} /><span>Spannung</span></label>
          <label><input type="radio" name="{uid}-mode" checked={mode === 'capacity'} disabled={!canC}
            onchange={() => chosen = 'capacity'} /><span>Kapazität</span></label>
        </div>
      </div>
      <div class="legend">
        <span><i class="sw normal"></i>Zelle</span>
        {#if weakLabel}<span><i class="sw weak"></i>{weakLabel}</span>{/if}
        {#if tones.has('warn')}<span><i class="sw warn"></i>Warnung</span>{/if}
        {#if tones.has('alarm')}<span><i class="sw alarm"></i>Alarm</span>{/if}
        {#if weakNote}<span>{weakNote}</span>{/if}
      </div>
      <div class="plot" bind:clientWidth={width}>
        <svg bind:this={svgEl} role="img" aria-label={summary} width={W} height={H + AXIS}
          viewBox="0 0 {W} {H + AXIS}" onpointermove={move} onpointerleave={() => hover = null}>
          {#if tip}<rect class="col" x={LEFT + (shown ?? 0) * slot} y={TOP - 4} width={slot} height={H - TOP - BOTTOM + 8} />{/if}
          {#each scale.ticks as t}
            <line class={t === 0 ? 'zero' : 'grid'} x1={LEFT} x2={W - RIGHT} y1={y(t)} y2={y(t)} />
            <text class="ax" x={LEFT - 6} y={y(t) + 3.5} text-anchor="end">{tickLabel(t, scale.step)}</text>
          {/each}
          {#each report.cells as c, i (c.index)}
            {@const v = values[i]}
            {#if v !== null}
              <path class="bar {cellTone(c, ranks.get(c.index))}" data-cell={c.index}
                d={barPath(LEFT + i * slot + (slot - barW) / 2, barW, y(0), barEnd(v))} />
            {/if}
          {/each}
          {#each labels as l}
            <text class="lab" x={l.x} y={l.y} text-anchor="middle">{l.text}</text>
          {/each}
          {#each xTicks as t}
            <text class="ax" x={LEFT + (t - 0.5) * slot} y={H + 13} text-anchor="middle">{t}</text>
          {/each}
        </svg>
        <!-- Zellwähler für die Tastatur: Pfeiltasten wandern durch die Zellen, der Tooltip
             zeigt die gewählte, Screenreader lesen dieselben Werte vor. -->
        <input class="pick" type="range" min="1" max={Math.max(1, n)} step="1" bind:value={pick}
          aria-label="Zelle im Diagramm wählen" aria-valuetext={pickText}
          onfocus={() => focused = true} onblur={() => focused = false} />
        {#if tip}
          <div class="tip" style={tip.side}>
            <div class="tt">Zelle {tip.cell.index}</div>
            {#each tip.rows as [k, v]}
              <div class="tr"><span class="k">{k}</span> <span class="v">{v}</span></div>
            {/each}
          </div>
        {/if}
      </div>
      <div class="axname">Zelle 1 bis {n}, Werte in {unit}</div>
    {:else}
      <p class="none">Das OVMS meldet keine Zellspannungen und keine Zellkapazitäten.</p>
    {/if}

    <!-- Ohne Zellwerte keine Aussage zu Warnstufen (etwa nach einem Neustart des OVMS bei
         schlafendem Auto: Metriken ohne Wert). -->
    {#if canV || canC || notable.length}
      <div class="sec">
        <div class="st">Auffällige Zellen</div>
        {#if notable.length}
          <ul class="notable">
            {#each notable as { cell, rank } (cell.index)}
              <li>
                <i class="sw {cellTone(cell, rank ?? undefined)}"></i>
                <span class="cn">Zelle {cell.index}</span>
                {#if rank}<span class="why">{rankWhy(cell, rank, report.cells)}</span>{/if}
                <span class="vals">{notableParts(cell, report).join(' · ')}</span>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="none">Keine Zelle mit Warnstufe.</p>
        {/if}
        <p class="note">{ALERT_NOTE}</p>
      </div>
    {/if}

    {#if report.temps.length}
      <div class="sec temps">
        <div class="st">Temperaturfühler</div>
        <ul class="chips">
          {#each report.temps as t (t.index)}
            <li class="chip" class:warn={t.alert > 0}
              title="Fühler {t.index}: Tiefst {orNone(t.min, formatTemp)}, Höchst {orNone(t.max, formatTemp)}, Warnstufe {alertText(t.alert)}">
              {t.index}: {orNone(t.temp, formatTemp)}{t.alert > 0 ? ` (${alertText(t.alert)})` : ''}
            </li>
          {/each}
        </ul>
      </div>
    {/if}

    {#if n || report.temps.length}
      <p class="note since">{statsSinceText(report.stats_since_secs)}</p>
    {/if}

    {#if n}
      <details bind:open={tableOpen}>
        <summary>Alle {n} Zellen als Tabelle</summary>
        {#if tableOpen}
          <div class="tablewrap">
            <table>
              <thead>
                <tr><th>Zelle</th><th>Spannung</th><th>Abweichung</th><th>Tiefst</th><th>Höchst</th>
                  <th>größte Abw.</th><th>Kapazität</th><th>Abweichung</th><th>kleinste Kap.</th><th>Warnstufe</th></tr>
              </thead>
              <tbody>
                {#each report.cells as c (c.index)}
                  <tr>
                    <td>{c.index}</td>
                    <td>{orNone(c.voltage, formatVolt)}</td>
                    <td>{orNone(voltageDev(c, vAvg), formatSignedMv)}</td>
                    <td>{orNone(c.voltage_min, formatVolt)}</td>
                    <td>{orNone(c.voltage_max, formatVolt)}</td>
                    <td>{orNone(c.dev_max, formatSignedMv)}</td>
                    <td>{orNone(c.capacity_ah, formatAh)}</td>
                    <td>{orNone(capacityDevPercent(c, cAvg), formatSignedPercent)}</td>
                    <td>{orNone(c.capacity_min_ah, formatAh)}</td>
                    <td>{alertText(c.alert)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </details>
    {/if}
  {/if}
  <!-- Immer, auch ohne Antwort vom OVMS. -->
  <p class="disclaimer">{CELLS_DISCLAIMER}</p>
</div>
<style>
  .cells { background: var(--card); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px 14px; box-shadow: var(--shadow); }
  .head { display: flex; align-items: center; gap: 10px; }
  .ic { width: 30px; height: 30px; border-radius: 9px; background: #f1f5fb; display: flex; align-items: center; justify-content: center; font-size: 16px; }
  .nm { font-weight: 700; font-size: 14px; }
  .pill { margin-left: auto; font-size: 11px; font-weight: 700; padding: 3px 10px; border-radius: 20px; }
  .pill.ok { background: #e9f7ee; color: var(--ok); }
  .pill.sleep { background: #eef1f6; color: #8a96ab; }

  .stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 8px; margin-top: 10px; }
  .stat { border: 1px solid var(--border); border-radius: 10px; padding: 8px 10px; }
  .stat .lbl { font-size: 12px; color: var(--muted); font-weight: 700; }
  .stat .val { margin-top: 2px; font-weight: 700; font-size: 15px; }
  .stat .sub { margin-top: 2px; font-size: 11px; line-height: 1.4; color: var(--muted); }
  .stat .qual { font-size: 11px; font-weight: 600; color: var(--muted); }

  .chead { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; margin-top: 14px; }
  .ct { font-size: 12.5px; font-weight: 700; }
  .seg { display: inline-flex; padding: 3px; gap: 3px; border-radius: 10px; background: var(--bg); }
  .seg label { margin: 0; position: relative; }
  .seg input { position: absolute; opacity: 0; width: 1px; height: 1px; margin: 0; }
  .seg span { display: block; padding: 4px 12px; border-radius: 8px; font-size: 12px; font-weight: 600; color: var(--muted); cursor: pointer; }
  .seg input:checked + span { background: var(--card); color: var(--text); box-shadow: var(--shadow); }
  .seg input:focus-visible + span { outline: 2px solid var(--accent); outline-offset: 1px; }
  .seg input:disabled + span { opacity: 0.5; cursor: default; }

  .legend { display: flex; flex-wrap: wrap; gap: 4px 14px; margin-top: 6px; font-size: 11px; color: var(--muted); }
  .legend span { display: inline-flex; align-items: center; gap: 5px; }
  /* Balkenfarben: Grau für alle Zellen, Akzent für die schwächsten, Gelb und Rot nur für die
     Warnstufen des OVMS. Gelb und Rot stehen hier als Fläche; die Tokens --warn und --danger
     sind Schriftfarben (theme.test.mjs). */
  .sw { display: inline-block; width: 10px; height: 10px; border-radius: 3px; flex: none; background: #bcc5d3; }
  .sw.weak { background: var(--accent-area); }
  .sw.warn { background: #eda100; }
  .sw.alarm { background: #e5484d; }

  .plot { position: relative; margin-top: 4px; border-radius: 8px; }
  .plot:focus-within { outline: 2px solid var(--accent); outline-offset: 2px; }
  svg { display: block; color: var(--muted); touch-action: pan-y; }
  .grid { stroke: var(--border); stroke-width: 1; shape-rendering: crispEdges; }
  .zero { stroke: #9aa6ba; stroke-width: 1; shape-rendering: crispEdges; }
  .col { fill: var(--bg); }
  .ax { font-size: 10px; fill: currentColor; font-variant-numeric: tabular-nums; }
  .lab { font-size: 10px; font-weight: 700; fill: currentColor; }
  .bar { fill: #bcc5d3; }
  .bar.weak { fill: var(--accent-area); }
  .bar.warn { fill: #eda100; }
  .bar.alarm { fill: #e5484d; }
  .pick { position: absolute; left: 0; bottom: 0; width: 1px; height: 1px; opacity: 0; margin: 0; }
  .tip { position: absolute; top: 4px; pointer-events: none; min-width: 190px; padding: 8px 10px; border-radius: 10px; background: var(--card); border: 1px solid var(--border); box-shadow: var(--shadow); font-size: 11.5px; line-height: 1.45; }
  .tip .tt { font-weight: 800; margin-bottom: 2px; }
  .tip .tr { display: flex; justify-content: space-between; gap: 12px; }
  .tip .k { color: var(--muted); }
  .tip .v { font-weight: 700; white-space: nowrap; }
  .axname { margin-top: 2px; font-size: 11px; color: var(--muted); }

  .sec { margin-top: 12px; }
  .st { font-size: 12.5px; font-weight: 700; }
  .notable { list-style: none; margin: 6px 0 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .notable li { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 8px; border: 1px solid var(--border); border-radius: 10px; padding: 6px 10px; font-size: 12px; }
  .notable .sw { align-self: center; }
  .notable .cn { font-weight: 800; }
  .notable .why { font-size: 11px; font-weight: 700; color: var(--muted); }
  .notable .vals { flex-basis: 100%; color: #45536e; }
  .chips { list-style: none; padding: 0; display: flex; flex-wrap: wrap; gap: 6px; margin: 6px 0 0; }
  .chip { font-size: 11.5px; font-weight: 600; padding: 3px 8px; border-radius: 8px; background: #f4f7fb; color: #45536e; cursor: help; white-space: nowrap; }
  .chip.warn { background: #fff5e6; color: var(--warn); }
  .note { margin: 6px 0 0; font-size: 11px; line-height: 1.4; color: var(--muted); }
  .note.since { margin-top: 10px; }
  .none { margin: 6px 0 0; font-size: 12px; color: var(--muted); }

  details { margin-top: 10px; font-size: 12px; }
  summary { cursor: pointer; font-weight: 700; color: #45536e; }
  .tablewrap { overflow-x: auto; margin-top: 6px; }
  table { border-collapse: collapse; font-size: 11.5px; font-variant-numeric: tabular-nums; white-space: nowrap; }
  th, td { padding: 3px 8px; border-bottom: 1px solid var(--border); text-align: right; }
  th { color: var(--muted); font-weight: 700; }
  th:first-child, td:first-child { text-align: left; }
  .disclaimer { margin: 10px 0 0; font-size: 11px; line-height: 1.4; color: var(--muted); }
</style>
