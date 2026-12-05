<script lang="ts">
  // Der smart fortwo 451 in der Seitenansicht, nachgezeichnet nach Mareks eigenem Foto und von
  // ihm abgenommen (Geometrie aus smart451.ts, erzeugt mit app/design/gen_smart451.py).
  // Farben nur über CSS-Variablen:
  // Karosserie, Tridion und Dach nach dem eigenen Auto, der Rest aus theme.css.
  // moving: Ladeanzeige. Die Straße reicht links und rechts über das Auto hinaus und läuft
  // weich aus, die Markierung zieht vorbei, die Räder drehen sich, die Karosserie wippt.
  // Ohne moving (Vorschau): der Ausschnitt der Zeichnung mit stehender Straße.
  import { SMART451 as S } from '../smart451';
  import { carColors, type Vehicle } from '../vehicle';

  let { vehicle, moving = false }: { vehicle: Vehicle; moving?: boolean } = $props();

  const uid = $props.id();
  const colors = $derived(carColors(vehicle));
  // Fahrende Szene: 450 breit (Auto 141 bis 413 mittig), Straße 16 hoch mit Mittelstrich.
  const viewBox = $derived(moving ? '52 184 450 194' : S.VIEWBOX);
  // Fünf Radbolzen, wie gezeichnet.
  const BOLTS: [number, number][] = [[0, -11], [10.5, -3.4], [6.5, 8.9], [-6.5, 8.9], [-10.5, -3.4]];
  const [hx, hy] = S.HEAD;
  const [hrx, hry, hrot] = S.HEAD_SHAPE;
</script>

<svg class="car" class:moving {viewBox} aria-hidden="true" focusable="false"
  style:--car-body={colors.body} style:--car-tridion={colors.tridion} style:--car-roof={colors.roof}>
  <defs><clipPath id="{uid}-body"><path d={S.BODY} /></clipPath></defs>
  {#if moving}
    <rect class="road" x="52" y={S.ROAD_Y} width="450" height="16" />
    <line class="marks" x1="52" y1={S.ROAD_Y + 8} x2="502" y2={S.ROAD_Y + 8} />
  {:else}
    <rect class="road" x="128" y={S.ROAD_Y} width="298" height="6" rx="3" />
  {/if}
  <g class="shell">
    <path class="paint" d={S.BODY} />
    <path class="black" d={S.WELLS} />
    <path class="roof" d={S.REARWIN} />
    <g clip-path="url(#{uid}-body)">
      <path class="roof-edge" d={S.ROOF_EDGE} />
      <path class="rail" d={S.RAIL} />
      <path class="tridion" d={S.PILLAR} />
    </g>
    <path class="glass" d={S.WINDOW} />
    <path class="black" d={S.CORNER} />
    <path class="seal" d={S.SEAL} />
    <path class="strut" d={S.STRUT} />
    <path class="door" d={S.DOOR} />
    <ellipse class="tridion" cx={S.MIRROR[0]} cy={S.MIRROR[1]} rx="6.5" ry="5.6" />
    <ellipse class="lamp" cx={hx} cy={hy} rx={hrx} ry={hry} transform="rotate({hrot} {hx} {hy})" />
    {#each S.TAILS as [tx, ty]}<ellipse class="tail" cx={tx} cy={ty} rx="4.6" ry="5.2" />{/each}
  </g>
  {#each S.WHEELS as cx}
    <g transform="translate({cx} {S.WHEEL_Y})">
      <g class="wheel">
        <circle class="tyre" r="29.5" />
        <circle class="rim" r="21.6" />
        {#each BOLTS as [x, y]}<circle class="tyre" cx={x} cy={y} r="3.4" />{/each}
        <circle class="tyre" r="2.6" />
      </g>
    </g>
  {/each}
</svg>

<style>
  /* Größe gibt der Rahmen drumherum vor (Ladeanzeige, Vorschau). */
  .car { display: block; width: 100%; height: 100%; }
  /* Die Straße läuft an beiden Enden weich aus; das Auto (x 141 bis 413) bleibt voll. */
  .moving {
    overflow: hidden;
    -webkit-mask-image: linear-gradient(90deg, transparent, black 14%, black 86%, transparent);
    mask-image: linear-gradient(90deg, transparent, black 14%, black 86%, transparent);
  }
  .road { fill: var(--road); }
  .marks { stroke: var(--road-mark); stroke-width: 3.6; stroke-dasharray: 23.2 23.2; }
  .paint { fill: var(--car-body); }
  .roof-edge { fill: none; stroke: var(--car-roof); stroke-width: 4; }
  .rail { fill: none; stroke: var(--car-tridion); stroke-width: 6.5; }
  .tridion { fill: var(--car-tridion); }
  .glass { fill: var(--car-glass); }
  .roof { fill: var(--car-roof); }
  .seal { stroke: var(--car-tyre); stroke-width: 1.4; stroke-linecap: round; }
  .strut { stroke: var(--car-tyre); stroke-width: 2.2; stroke-linecap: round; }
  .door { fill: none; stroke: var(--car-tyre); stroke-width: 1.2; stroke-linecap: round; opacity: 0.7; }
  .black { fill: var(--car-tyre); }
  .lamp { fill: var(--car-lamp); }
  .tail { fill: var(--car-tail); }
  .tyre { fill: var(--car-tyre); }
  .rim { fill: var(--car-rim); }

  /* Ein Rad (Durchmesser 59) rollt in 1,2 s einmal ab, das sind 154,5 Einheiten je Sekunde.
     Die Markierung (Muster 46,4) zieht gleich schnell vorbei: 46,4 in 0,3 s. */
  .moving .marks { animation: pass 0.3s linear infinite; }
  .moving .wheel { transform-box: fill-box; transform-origin: center; animation: roll 1.2s linear infinite; }
  .moving .shell { animation: bob 0.7s ease-in-out infinite alternate; }
  @keyframes pass { to { stroke-dashoffset: 46.4; } }
  @keyframes roll { to { transform: rotate(360deg); } }
  @keyframes bob { to { transform: translateY(-2.5px); } }

  /* Bewegung reduzieren: Das Auto steht, die Markierung ist weg. */
  @media (prefers-reduced-motion: reduce) {
    .moving .wheel, .moving .shell { animation: none; }
    .moving .marks { display: none; }
  }
</style>
