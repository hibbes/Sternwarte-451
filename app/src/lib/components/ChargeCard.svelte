<script lang="ts">
  import type { ChargeOut, SessionOut } from '../types';
  import {
    sessionRow, hasCells, openHint, fetchLines, weakTable, temperatureRows, trendLines, scale,
    splitByGaps, pathD, tickText, formatStart, CHARGE_FOOTER, NO_CELLS_HINT, EMPTY_TEXT,
    TREND_EMPTY, decimal, orNone, type Axis,
  } from '../charge';
  let { out }: { out: ChargeOut } = $props();

  const NB = String.fromCharCode(0xa0);
  const rows = $derived(out.sessions.map(s => sessionRow(s)));
  const lines = $derived(out.fetch ? fetchLines(out.fetch) : []);
  // Gewählt wird über die Startzeit; verschwindet der Ladevorgang, zeigt die Karte wieder die Liste.
  let chosen = $state<number | null>(null);
  const session = $derived(out.sessions.find(s => s.start === chosen) ?? null);

  // Diagramme: feste Zeichenfläche, die SVG-Breite folgt der Karte (viewBox).
  const W = 640, H = 170, L = 42, R = 42, T = 8, B = 24;
  interface Data { t: number; x: number; y: number }
  /** pct: Werte von 0 bis 100 %, auf die linke Achse umgerechnet (0 unten, 100 oben) und nicht
   *  Teil ihrer Skala; die rechte Beschriftung 0 bis 100 % gehört dazu. */
  interface Spec { cls: string; label: string; data: (Data | null)[]; pct?: boolean }
  interface Plot {
    lines: { cls: string; label: string; d: string }[];
    xa: Axis; ya: Axis; xTicks: number[];
  }
  function plot(specs: Spec[], gaps: [number, number][], xTicks?: number[], zero = false): Plot {
    const pts = specs.flatMap(s => s.data.filter((p): p is Data => p !== null));
    const xa = scale(pts.map(p => p.x), W - L - R, false);
    const own = specs.filter(s => !s.pct).flatMap(s => s.data.filter((p): p is Data => p !== null));
    const ya = scale([...(zero ? [0] : []), ...own.map(p => p.y)], H - T - B);
    return {
      xa, ya, xTicks: xTicks ?? xa.ticks,
      lines: specs.map(s => ({
        cls: s.cls, label: s.label,
        d: pathD(splitByGaps(s.data.map(p => p && {
          t: p.t, x: L + xa.pos(p.x), y: T + ya.pos(s.pct ? (p.y / 100) * ya.hi + (1 - p.y / 100) * ya.lo : p.y),
        }), gaps)),
      })),
    };
  }

  // Leistung und Ladestand über die Zeit (Minuten seit Beginn). Der Ladestand liegt auf der
  // rechten Achse (0 bis 100 %), seine Werte werden dafür auf die Leistungsachse umgerechnet.
  const timePlot = $derived.by<Plot | null>(() => {
    const s = session;
    if (!s || !s.series.length) return null;
    const t0 = s.series[0].t;
    const kw = s.series.map(p => (p.kw === null ? null : { t: p.t, x: (p.t - t0) / 60, y: p.kw }));
    const soc = s.series.map(p => (p.soc === null ? null : { t: p.t, x: (p.t - t0) / 60, y: p.soc }));
    return plot([
      { cls: 'la', label: 'Leistung (kW)', data: kw },
      { cls: 'lb', label: 'Ladestand (%)', data: soc, pct: true },
    ], s.gaps, undefined, true);
  });
  // Rechte Achse: 0 bis 100 % über die Höhe der linken Achse.
  const socTicks = $derived.by(() => {
    const p = timePlot;
    if (!p) return [];
    return [0, 25, 50, 75, 100].map(v => ({ v, y: T + p.ya.pos((v / 100) * p.ya.hi + (1 - v / 100) * p.ya.lo) }));
  });

  // Zellspanne über den Ladestand: kleinste, mittlere, größte Zellspannung in mV.
  const cellPlot = $derived.by<Plot | null>(() => {
    const s = session;
    if (!s || !hasCells(s)) return null;
    const get = (f: (c: SessionOut['cells'][number]) => number): (Data | null)[] =>
      s.cells.map(c => (c.soc === null ? null : { t: c.t, x: c.soc, y: f(c) }));
    return plot([
      { cls: 'la', label: 'kleinste', data: get(c => c.min) },
      { cls: 'lb', label: 'Mittel', data: get(c => c.mean) },
      { cls: 'lc', label: 'größte', data: get(c => c.max) },
    ], s.gaps);
  });

  // Verlauf bei etwa 80 %: Abweichung der drei schwächsten Zellen je Ladevorgang.
  const trend = $derived(out.trend);
  const tLines = $derived(trendLines(trend));
  const trendPlot = $derived.by<Plot | null>(() => {
    if (trend.length < 2) return null;
    const cls = ['la', 'lb', 'lc'];
    return plot(tLines.map((l, i) => ({
      cls: cls[i], label: `Zelle ${l.cell}`,
      data: l.values.map((v, k) => (v === undefined ? null : { t: trend[k].start, x: k, y: v })),
    })), [], trend.map((_, k) => k));
  });
  const trendText = $derived(tLines.map(l => `Zelle ${l.cell}: ${l.values.map(v => `${decimal(v, 0)}${NB}mV`).join(', ')}`).join('; '));
  // Beschriftung unter dem Verlauf: Datum des Ladevorgangs an jeder Marke.
  const stamp = (v: number): string => (trend[v] ? formatStart(trend[v].start).split(',')[0] : '');
  const fmtMin = (v: number) => `${tickText(v)}${NB}min`;
</script>

<!-- Ein Diagramm: Gitter und linke Achse, Linien (Lücken trennen sie), optional rechte Achse. -->
{#snippet chart(pl: Plot, xLabel: (v: number) => string, label: string, rightTicks: { v: number; y: number }[])}
  <svg viewBox="0 0 {W} {H}" role="img" aria-label={label} class="svg">
    {#each pl.ya.ticks as t}
      <line class="grid" x1={L} x2={W - R} y1={T + pl.ya.pos(t)} y2={T + pl.ya.pos(t)} />
      <text class="ax" x={L - 4} y={T + pl.ya.pos(t) + 3} text-anchor="end">{tickText(t)}</text>
    {/each}
    {#each pl.xTicks as t}
      <text class="ax" x={L + pl.xa.pos(t)} y={H - 8}
        text-anchor={pl.xa.pos(t) > W - L - R - 24 ? 'end' : 'middle'}>{xLabel(t)}</text>
    {/each}
    {#each rightTicks as t}
      <text class="ax" x={W - R + 4} y={t.y + 3}>{t.v}</text>
    {/each}
    {#each pl.lines as l}<path class="line {l.cls}" d={l.d} />{/each}
  </svg>
  <div class="legend">
    {#each pl.lines as l}<span><i class="sw {l.cls}"></i>{l.label}</span>{/each}
  </div>
{/snippet}

<div class="charge">
  <div class="head">
    <span class="ic">🔌</span>
    <div class="nm">Ladevorgänge</div>
  </div>

  {#each lines as l}<p class="fl {l.tone}">{l.text}</p>{/each}

  {#if session}
    {@const r = sessionRow(session)}
    {@const hint = openHint(session)}
    <div class="back">
      <button type="button" class="link" onclick={() => chosen = null}>Zurück zur Liste</button>
    </div>
    <div class="st">{r.date}</div>
    {#if hint}<p class="fl muted">{hint}</p>{/if}
    <div class="stats">
      <div class="stat"><div class="lbl">Dauer</div><div class="val">{r.duration}</div></div>
      <div class="stat"><div class="lbl">Ladestand</div><div class="val">{r.soc}</div></div>
      <div class="stat"><div class="lbl">Energie</div><div class="val">{r.kwh}</div></div>
      <div class="stat"><div class="lbl">Leistung</div>
        <div class="val">höchste {r.kwMax}</div>
        <div class="sub">Mittel {orNone(session.kw_mean, v => `${decimal(v, 1)}${NB}kW`)}</div></div>
    </div>

    {#if timePlot}
      <div class="sec">
        <div class="ct">Leistung und Ladestand über die Zeit</div>
        {@render chart(timePlot, fmtMin, 'Leistung in kW (links) und Ladestand in Prozent (rechts) über die Zeit in Minuten', socTicks)}
      </div>
    {/if}

    {#if cellPlot}
      <div class="sec">
        <div class="ct">Zellspannung über den Ladestand (mV)</div>
        {@render chart(cellPlot, v => `${tickText(v)}${NB}%`, 'Kleinste, mittlere und größte Zellspannung in Millivolt über den Ladestand in Prozent', [])}
        <div class="axname">Spreizung am Anfang {orNone(session.spread_start_mv, v => `${v}${NB}mV`)},
          bei 50 % {orNone(session.spread_50_mv, v => `${v}${NB}mV`)},
          am Ende {orNone(session.spread_end_mv, v => `${v}${NB}mV`)}</div>
      </div>
      <div class="sec">
        <div class="ct">Fünf schwächste Zellen</div>
        <table>
          <thead><tr><th>Zelle</th><th>Abweichung vom Mittel</th></tr></thead>
          <tbody>{#each weakTable(session) as w}<tr><td>{w.cell}</td><td>{w.dev}</td></tr>{/each}</tbody>
        </table>
      </div>
    {:else}
      <p class="fl warn">{NO_CELLS_HINT}</p>
    {/if}

    <div class="sec">
      <div class="ct">Höchste Temperaturen</div>
      <table>
        <tbody>{#each temperatureRows(session) as t}<tr><td>{t.label}</td><td>{t.value}</td></tr>{/each}</tbody>
      </table>
    </div>
  {:else if rows.length}
    <ul class="list">
      {#each rows as r (r.key)}
        <li>
          <button type="button" class="row" onclick={() => chosen = r.key}>
            <span class="d">{r.date}</span>
            <span>{r.duration}</span>
            <span>{r.soc}</span>
            <span>{r.kwh}</span>
            <span>höchste {r.kwMax}</span>
            <span>Zellspanne {r.spread}</span>
            {#if r.hint}<span class="hint">{r.hint}</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="none">{EMPTY_TEXT}</p>
  {/if}

  {#if !session && rows.length}
    <div class="sec">
      <div class="ct">Verlauf bei 80 %</div>
      {#if trendPlot}
        {@render chart(trendPlot, stamp, `Abweichung der drei schwächsten Zellen vom Mittel in Millivolt bei etwa 80 Prozent Ladestand. ${trendText}`, [])}
      {:else if tLines.length}
        <p class="none">Erst ein Ladevorgang bei etwa 80 %. {trendText}</p>
      {:else}
        <p class="none">{TREND_EMPTY}</p>
      {/if}
    </div>
  {/if}

  {#if out.problems.length}
    <details class="problems">
      <summary>Hinweise zu den Ladedateien ({out.problems.length})</summary>
      <ul>{#each out.problems as p}<li>{p}</li>{/each}</ul>
    </details>
  {/if}

  {#if out.sessions.length}<p class="foot">{CHARGE_FOOTER}</p>{/if}
</div>

<style>
  .charge { background: var(--card); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px 14px; box-shadow: var(--shadow); }
  .head { display: flex; align-items: center; gap: 10px; }
  .ic { width: 30px; height: 30px; border-radius: 9px; background: var(--bg); display: flex; align-items: center; justify-content: center; font-size: 16px; }
  .nm { font-weight: 700; font-size: 14px; }
  .fl { margin: 8px 0 0; font-size: 12px; line-height: 1.45; }
  .fl.ok { color: var(--ok); font-weight: 600; }
  .fl.bad { color: var(--danger); font-weight: 600; }
  .fl.warn { color: var(--warn); font-weight: 600; }
  .fl.muted { color: var(--muted); }
  .none { margin: 8px 0 0; font-size: 12px; color: var(--muted); }

  .list { list-style: none; margin: 10px 0 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .row { width: 100%; display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 14px; text-align: left; font: inherit; font-size: 12px; color: var(--text); background: var(--card); border: 1px solid var(--border); border-radius: 10px; padding: 7px 10px; cursor: pointer; }
  .row:hover { border-color: var(--accent); }
  .row:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
  .row .d { font-weight: 700; }
  .row .hint { flex-basis: 100%; color: var(--muted); }

  .back { margin-top: 10px; }
  .link { font: inherit; font-size: 12px; font-weight: 600; color: var(--accent); background: none; border: 0; padding: 0; cursor: pointer; text-decoration: underline; }
  .st { margin-top: 8px; font-size: 13px; font-weight: 700; }
  .stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 8px; margin-top: 8px; }
  .stat { border: 1px solid var(--border); border-radius: 10px; padding: 8px 10px; }
  .stat .lbl { font-size: 12px; color: var(--muted); font-weight: 700; }
  .stat .val { margin-top: 2px; font-weight: 700; font-size: 15px; }
  .stat .sub { margin-top: 2px; font-size: 11px; color: var(--muted); }

  .sec { margin-top: 14px; }
  .ct { font-size: 12.5px; font-weight: 700; }
  .svg { display: block; width: 100%; height: auto; color: var(--muted); margin-top: 4px; }
  .grid { stroke: var(--border); stroke-width: 1; shape-rendering: crispEdges; }
  .ax { font-size: 10px; fill: currentColor; font-variant-numeric: tabular-nums; }
  .line { fill: none; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  /* Linienfarben als Strich und Rahmen (nie als Fläche oder Schrift): ein Token, eine Rolle. */
  .line.la { stroke: var(--accent); }
  .line.lb { stroke: var(--code); }
  .line.lc { stroke: var(--warn); }
  .sw.la { border-top-color: var(--accent); }
  .sw.lb { border-top-color: var(--code); }
  .sw.lc { border-top-color: var(--warn); }
  .legend { display: flex; flex-wrap: wrap; gap: 4px 14px; margin-top: 4px; font-size: 11px; color: var(--muted); }
  .legend span { display: inline-flex; align-items: center; gap: 5px; }
  .sw { display: inline-block; width: 16px; height: 0; border-top: 3px solid; border-radius: 2px; flex: none; }
  .axname { margin-top: 2px; font-size: 11px; color: var(--muted); }

  table { margin-top: 4px; border-collapse: collapse; font-size: 12px; }
  th, td { text-align: left; padding: 3px 18px 3px 0; font-variant-numeric: tabular-nums; }
  th { color: var(--muted); font-weight: 600; }

  .problems { margin-top: 12px; font-size: 11.5px; color: var(--muted); }
  .problems summary { cursor: pointer; }
  .problems ul { margin: 4px 0 0; padding-left: 18px; }
  .foot { margin: 12px 0 0; font-size: 11px; line-height: 1.4; color: var(--muted); }
</style>
