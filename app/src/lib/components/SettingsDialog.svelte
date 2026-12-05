<script lang="ts">
  import { saveConn, vehicle, saveVehicle } from '../stores';
  import { api } from '../api';
  import { connTestText, failedStatus, HOST_MISSING, HOST_PLACEHOLDER } from '../status';
  import type { StatusReport } from '../types';
  import { TRIDION_PAINTS, BODY_PAINTS, paintName, type Paint, type Vehicle } from '../vehicle';
  import SmartCar from './SmartCar.svelte';
  import ColorPicker from './ColorPicker.svelte';
  // testing nach außen gebunden, busy von außen: solange irgendeine OVMS-Abfrage läuft,
  // startet der Verbindungstest nicht (keine zweite SSH-Sitzung parallel). host: der
  // gespeicherte Host, leer ohne Zugangsdaten.
  let { open = $bindable(), testing = $bindable(false), busy = false, host = '' } = $props();
  const uid = $props.id();
  let pw = $state(''); let showPw = $state(false);
  // Ergebnis des Verbindungstests in Klartext (connTestText), bei einem Fehlschlag dazu die
  // erste Fehlerzeile von ssh.
  let msg = $state(''); let failed = $state(false); let detail = $state('');
  async function save() {
    const h = host.trim();
    if (!h) { msg = HOST_MISSING; failed = true; detail = ''; return; }
    // Alte Meldung weg: Auch dasselbe Ergebnis wie beim letzten Mal wird so neu angesagt.
    msg = ''; failed = false; detail = '';
    testing = true;
    try {
      // Der Test liest die Status-Sitzung (nur Metriken, kein CAN-Senden).
      let r: StatusReport;
      try {
        r = await api.testConnection(h, pw);
      } catch (e) {
        r = failedStatus(e);
      }
      msg = connTestText(r, h);
      failed = !r.reachable;
      detail = r.reachable ? '' : (r.error?.detail ?? '');
      if (r.reachable) {
        try {
          await saveConn(h, pw, r);
          close();
        } catch (e) {
          msg = `Verbindung steht, aber nicht gespeichert: ${e}`;
          failed = true;
        }
      }
    } finally {
      testing = false;
    }
  }

  // Dein smart: Jede Wahl gilt sofort und wird in vehicle.json gespeichert (ohne SSH).
  // "frei" öffnet den Farbwähler; eine Farbe außerhalb der Vorgaben gilt ebenfalls als frei.
  let tridionFreeChosen = $state(false);
  let bodyFreeChosen = $state(false);
  const tridionFree = $derived(tridionFreeChosen || paintName(TRIDION_PAINTS, $vehicle.tridion) === null);
  const bodyFree = $derived(bodyFreeChosen || paintName(BODY_PAINTS, $vehicle.body) === null);
  let vmsg = $state('');
  async function keep(next: Vehicle) {
    try {
      await saveVehicle(next);
      vmsg = '';
    } catch (e) {
      vmsg = `Nicht gespeichert: ${e}`;
    }
  }
  function close() {
    open = false;
    tridionFreeChosen = false; bodyFreeChosen = false;
  }

  type Part = 'tridion' | 'body';
  const groups: { part: Part; title: string; paints: Paint[] }[] = [
    { part: 'tridion', title: 'Tridion', paints: TRIDION_PAINTS },
    { part: 'body', title: 'Karosserie', paints: BODY_PAINTS },
  ];
  const isFree = (part: Part) => part === 'tridion' ? tridionFree : bodyFree;
  function choose(part: Part, hex: string) {
    if (part === 'tridion') tridionFreeChosen = false; else bodyFreeChosen = false;
    keep({ ...$vehicle, [part]: hex });
  }
  function chooseFree(part: Part) {
    if (part === 'tridion') tridionFreeChosen = true; else bodyFreeChosen = true;
  }
</script>
{#if open}
<div class="backdrop">
  <div class="dialog" role="dialog" aria-modal="true" aria-label="Einstellungen">
    <section>
      <h3>OVMS verbinden</h3>
      <label>Host<input bind:value={host} placeholder={HOST_PLACEHOLDER} /></label>
      <label>Modul-Passwort
        <div class="pwrow">
          {#if showPw}
            <input type="text" bind:value={pw} />
          {:else}
            <input type="password" bind:value={pw} />
          {/if}
          <button type="button" class="eye" title={showPw ? 'Passwort verbergen' : 'Passwort anzeigen'} onclick={() => showPw = !showPw}>{showPw ? '🙈' : '👁'}</button>
        </div>
      </label>
      <!-- Ansage für Screenreader: die Region steht immer im DOM, nur ihr Inhalt wechselt
           (wie die Ladeanzeige auf der Seite). Sie sagt das Ergebnis samt Zeile von ssh an. -->
      <div class="result" role="status" aria-live="polite">
        {#if msg}<p class="msg test" class:bad={failed}>{msg}</p>{/if}
        {#if detail}<p class="detail">{detail}</p>{/if}
      </div>
      <div class="row">
        <button class="btn p" onclick={save} disabled={testing || busy}>{testing ? 'Teste...' : 'Verbinden'}</button>
      </div>
    </section>

    <section class="mine">
      <h3>Dein smart</h3>
      <p class="hint">So fährt er in der Ladeanzeige. Jede Wahl gilt sofort.</p>
      <div class="stage"><SmartCar vehicle={$vehicle} /></div>

      {#each groups as g (g.part)}
        <fieldset>
          <legend>{g.title} <span class="chosen">{isFree(g.part) ? 'frei' : paintName(g.paints, $vehicle[g.part])}</span></legend>
          <div class="swatches">
            {#each g.paints as p (p.hex)}
              <label class="sw" title={p.name}>
                <input type="radio" name="{uid}-{g.part}" value={p.hex}
                  checked={!isFree(g.part) && $vehicle[g.part] === p.hex} onchange={() => choose(g.part, p.hex)} />
                <span class="dot" style:background={p.hex}></span>
                <span class="sr-only">{p.name}</span>
              </label>
            {/each}
            <label class="sw free" title="Frei wählen">
              <input type="radio" name="{uid}-{g.part}" value="frei" checked={isFree(g.part)}
                onchange={() => chooseFree(g.part)} />
              <span class="dot spectrum">{#if isFree(g.part)}<span class="own" style:background={$vehicle[g.part]}></span>{/if}</span>
              <span class="sr-only">frei</span>
            </label>
          </div>
          {#if isFree(g.part)}
            <ColorPicker value={$vehicle[g.part]}
              onInput={hex => vehicle.set({ ...$vehicle, [g.part]: hex })}
              onCommit={hex => keep({ ...$vehicle, [g.part]: hex })} />
          {/if}
        </fieldset>
      {/each}

      <fieldset>
        <legend>Dach <span class="chosen">{$vehicle.cabrio ? 'Stoffverdeck, dunkelgrau' : 'Glasdach, dunkel getönt'}</span></legend>
        <div class="seg">
          <label><input type="radio" name="{uid}-roof" checked={$vehicle.cabrio}
            onchange={() => keep({ ...$vehicle, cabrio: true })} /><span>Cabrio</span></label>
          <label><input type="radio" name="{uid}-roof" checked={!$vehicle.cabrio}
            onchange={() => keep({ ...$vehicle, cabrio: false })} /><span>Coupé</span></label>
        </div>
      </fieldset>
      {#if vmsg}<p class="msg bad">{vmsg}</p>{/if}
    </section>

    <div class="row end">
      <button class="btn s" onclick={close}>Schließen</button>
    </div>
  </div>
</div>
{/if}
<style>
  .backdrop { position: fixed; inset: 0; background: #1b2a4a55; display: flex; align-items: center; justify-content: center; padding: 16px; }
  .dialog {
    background: var(--card); border-radius: var(--radius); padding: 20px; width: 440px; max-width: 100%;
    max-height: 100%; overflow-y: auto; box-shadow: var(--shadow);
  }
  h3 { margin: 0 0 6px; font-size: 15px; }
  section + section { margin-top: 18px; padding-top: 16px; border-top: 1px solid var(--border); }
  label { display: block; font-size: 13px; margin: 10px 0 4px; }
  input:not([type]), input[type=text], input[type=password] { width: 100%; padding: 8px; border: 1px solid var(--border); border-radius: 8px; }
  .pwrow { display: flex; gap: 6px; }
  .eye { flex: 0 0 auto; border: 1px solid var(--border); border-radius: 8px; background: #f1f5fb; cursor: pointer; padding: 0 10px; font-size: 15px; }
  .row { display: flex; gap: 10px; align-items: center; justify-content: flex-end; margin-top: 14px; }
  .msg.test { margin: 12px 0 0; line-height: 1.45; }
  .detail { margin: 4px 0 0; font-size: 11.5px; color: var(--muted); font-family: var(--mono); overflow-wrap: anywhere; }
  .row.end { margin-top: 18px; }
  .btn { border: none; border-radius: 10px; padding: 9px 14px; font-weight: 700; cursor: pointer; }
  .btn.p { background: var(--accent-area); color: #fff; } .btn.s { background: #eaf0f8; color: #38455c; }
  .msg { font-size: 13px; color: var(--muted); }
  .msg.bad { color: var(--danger); margin: 10px 0 0; }

  .hint { margin: 0 0 10px; font-size: 12.5px; color: var(--muted); }
  /* Die Vorschau: das eigene Auto auf seiner Straße, auf hellem Grund. */
  .stage { height: 150px; padding: 12px 18px 8px; border-radius: 10px; background: var(--bg); }
  fieldset { border: none; margin: 14px 0 0; padding: 0; min-width: 0; }
  legend { padding: 0; margin-bottom: 8px; font-size: 13px; font-weight: 700; }
  .chosen { font-weight: 500; color: var(--muted); margin-left: 4px; }
  .swatches { display: flex; flex-wrap: wrap; gap: 8px; }
  .sw { position: relative; margin: 0; cursor: pointer; }
  .sw input, .seg input { position: absolute; opacity: 0; width: 1px; height: 1px; margin: 0; }
  .dot {
    display: block; width: 28px; height: 28px; border-radius: 50%;
    box-shadow: inset 0 0 0 1px #1b2a4a26;
  }
  .sw input:checked + .dot { box-shadow: inset 0 0 0 1px #1b2a4a26, 0 0 0 2px var(--card), 0 0 0 4px var(--accent); }
  .sw input:focus-visible + .dot { outline: 2px solid var(--text); outline-offset: 6px; }
  /* "frei": der Farbkreis; ist eine eigene Farbe gewählt, steht sie in der Mitte. */
  .spectrum { background: conic-gradient(#e5484d, #f2c400, #6cb33f, #16b5a6, #1f4f9e, #8e44ad, #e5484d); display: flex; align-items: center; justify-content: center; }
  .own { width: 14px; height: 14px; border-radius: 50%; box-shadow: 0 0 0 2px var(--card); }
  .seg { display: inline-flex; padding: 3px; gap: 3px; border-radius: 10px; background: var(--bg); }
  .seg label { margin: 0; position: relative; }
  .seg span { display: block; padding: 6px 16px; border-radius: 8px; font-size: 13px; font-weight: 600; color: var(--muted); cursor: pointer; }
  .seg input:checked + span { background: var(--card); color: var(--text); box-shadow: var(--shadow); }
  .seg input:focus-visible + span { outline: 2px solid var(--accent); outline-offset: 1px; }
  .sr-only { position: absolute; width: 1px; height: 1px; margin: -1px; padding: 0; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; border: 0; }
</style>
