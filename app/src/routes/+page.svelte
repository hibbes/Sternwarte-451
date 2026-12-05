<script lang="ts">
  import { onMount } from 'svelte';
  import {
    conn, loadConn, loadVehicle, vehicleStatus, applyStatus, applyCards, applyAnswer, type Conn,
  } from '../lib/stores';
  import { api } from '../lib/api';
  import type { EcuReport, TyreReport, CellReport, ChargeOut, StatusReport } from '../lib/types';
  import { withTimes } from '../lib/format';
  import ConnectionBar from '../lib/components/ConnectionBar.svelte';
  import SpeechBubble from '../lib/components/SpeechBubble.svelte';
  import EcuCard from '../lib/components/EcuCard.svelte';
  import TyreCard from '../lib/components/TyreCard.svelte';
  import CellCard from '../lib/components/CellCard.svelte';
  import ChargeCard from '../lib/components/ChargeCard.svelte';
  import Dashboard from '../lib/components/Dashboard.svelte';
  import SettingsDialog from '../lib/components/SettingsDialog.svelte';
  import Busy from '../lib/components/Busy.svelte';
  import { busyText } from '../lib/busy';
  import {
    clearMessage, clearSummary, clearAllPlan, clearAllQuestion, canWriteToggle, CAN_WRITE_QUESTION,
  } from '../lib/clear';
  import { bubbleText, withCells } from '../lib/status';
  import ConfirmDialog from '../lib/components/ConfirmDialog.svelte';
  import StartNotice from '../lib/components/StartNotice.svelte';
  import { NOTICE_VERSION, noticeDue } from '../lib/notice';

  let reports = $state<EcuReport[]>([]);
  let tyre = $state<TyreReport | null>(null);
  let cells = $state<CellReport | null>(null);
  let charge = $state<ChargeOut | null>(null);
  let loading = $state(false);
  let settingsOpen = $state(false);
  let c = $state<Conn>({ host: '', password: '', ok: false, checking: false, checked: false, error: null });
  conn.subscribe(v => c = v);
  // Fahrzeugstatus fürs Dashboard (Verbindungstest beim Start, "Aktualisieren", HV-Akku).
  let status = $state<StatusReport | null>(null);
  vehicleStatus.subscribe(v => status = v);

  // Einmaliger Starthinweis vor dem ersten Verbindungsaufbau: 'pending' bis die gemerkte
  // Version gelesen ist, 'open' solange er steht, 'done' danach. Bis 'done' ist die Seite
  // gesperrt (inert), und erst dann lädt die App die Zugangsdaten und prüft die Verbindung.
  let notice = $state<'pending' | 'open' | 'done'>('pending');
  onMount(async () => {
    // Das eigene Auto liegt lokal (vehicle.json) und spricht das OVMS nicht an: sofort laden.
    loadVehicle();
    loadCharge();
    let seen = 0;
    try {
      seen = await api.loadNotice();
    } catch {
      seen = 0; // nicht lesbar: lieber einmal zu oft zeigen
    }
    if (noticeDue(seen)) { notice = 'open'; return; }
    notice = 'done';
    loadConn();
  });
  async function ackNotice() {
    notice = 'done';
    try {
      await api.saveNotice(NOTICE_VERSION);
    } catch (e) {
      toast = `Hinweis nicht gespeichert, er erscheint beim nächsten Start wieder: ${e}`;
    }
    loadConn();
  }
  function quitNotice() {
    api.quitApp().catch(e => { toast = `Beenden fehlgeschlagen: ${e}`; });
  }

  // Ehrliche Anzeige (status.ts): "Alles sauber" nur, wenn alle Karten geantwortet haben;
  // "verbunden" nur, solange die jüngste Sitzung eine Antwort des OVMS brachte. Jede Sitzung
  // trägt ihr Ergebnis in conn ein (applyStatus, applyCards, applyAnswer): Scheitert eine
  // spätere, zählen ältere Karten nicht mehr als Beleg.
  const bubble = $derived(bubbleText(reports));
  const connected = $derived(c.ok);

  // Ohne Host oder Passwort öffnet jeder OVMS-Knopf die Einstellungen.
  function needSettings(): boolean {
    if (c.host && c.password) return false;
    settingsOpen = true;
    return true;
  }

  // Jede OVMS-Abfrage setzt ihren Schalter im finally zurück und meldet einen Fehlschlag
  // als Hinweis: sonst bliebe die Ladeanzeige stehen und alle Knöpfe gesperrt.
  async function readAll() {
    if (needSettings()) return;
    if (ovmsBusy) return;
    loading = true;
    try {
      const r = await api.readAll(c.host, c.password);
      reports = r;
      applyCards(r);
    } catch (e) {
      toast = `Auslesen fehlgeschlagen: ${e}`;
    } finally {
      loading = false;
    }
  }

  let tyreLoading = $state(false);
  async function readTyres() {
    if (needSettings()) return;
    if (ovmsBusy) return;
    tyreLoading = true;
    try {
      const r = await api.tyrePressures(c.host, c.password);
      tyre = r;
      if (r.available) applyAnswer();
    } catch (e) {
      toast = `Reifendruck nicht gelesen: ${e}`;
    } finally {
      tyreLoading = false;
    }
  }

  // Zellwerte des Hochvoltakkus: eine Sitzung, die nur Metriken liest (kein CAN-Senden).
  let cellsLoading = $state(false);
  async function readCells() {
    if (needSettings()) return;
    if (ovmsBusy) return;
    cellsLoading = true;
    try {
      const r = await api.cellValues(c.host, c.password);
      cells = r;
      // Dieselben Metriken: Ladestand und SOH gehen ohne eigene Sitzung ins Dashboard.
      vehicleStatus.update(s => withCells(s, r));
      if (r.available) applyAnswer();
    } catch (e) {
      toast = `Zellwerte nicht gelesen: ${e}`;
    } finally {
      cellsLoading = false;
    }
  }

  // Ladevorgänge: beim Start nur die lokal gespeicherten (ohne OVMS), der Knopf holt neue vom
  // OVMS (eine Sitzung, nur lesen, danach Aufräumen der gesicherten Dateien).
  async function loadCharge() {
    try {
      charge = await api.chargeSessions();
    } catch (e) {
      toast = `Gespeicherte Ladevorgänge nicht gelesen: ${e}`;
    }
  }
  let chargeLoading = $state(false);
  async function readCharge() {
    if (needSettings()) return;
    if (ovmsBusy) return;
    chargeLoading = true;
    try {
      const r = await api.chargeFetch(c.host, c.password);
      charge = r;
      if (r.fetch?.available) applyAnswer();
    } catch (e) {
      toast = `Ladevorgänge nicht geholt: ${e}`;
    } finally {
      chargeLoading = false;
    }
  }

  // Fahrzeugstatus (Dashboard, "Aktualisieren"): eine Sitzung, nur Metriken, kein CAN-Senden.
  // Auch ohne Antwort zählt das Ergebnis: Die Kacheln zeigen "kein Wert" mit einer Zeile, warum
  // (dashNote), und die Leiste steht auf nicht erreichbar, mit Grund, sofern einer bekannt ist.
  let statusLoading = $state(false);
  async function refreshStatus() {
    if (needSettings()) return;
    if (ovmsBusy) return;
    statusLoading = true;
    try {
      applyStatus(await api.vehicleStatus(c.host, c.password));
    } catch (e) {
      toast = `Fahrzeugstatus nicht gelesen: ${e}`;
    } finally {
      statusLoading = false;
    }
  }

  // Zeitangaben eines Moduls (Knopf auf der Karte): genau eine SSH-Sitzung für die Codes,
  // die die Karte zeigt. Die Fehler werden dabei nicht neu gelesen, die Karte bleibt
  // stehen und bekommt nur die Zeitangaben. Nur eine OVMS-Abfrage zur Zeit: solange etwas
  // läuft, sind die anderen Knöpfe gesperrt.
  let timesFor = $state<string | null>(null);
  async function readTimes(name: string): Promise<void> {
    if (needSettings()) return;
    if (ovmsBusy) return;
    const card = reports.find(x => x.name === name);
    if (!card) return;
    const dtcs = card.faults.map(f => f.dtc_hex);
    timesFor = name;
    try {
      const out = await api.readTimes(c.host, c.password, name, dtcs);
      reports = reports.map(x => x.name === name ? withTimes(x, dtcs, out) : x);
    } catch (e) {
      toast = `Zeitangaben nicht gelesen: ${e}`;
    } finally {
      timesFor = null;
    }
  }

  // Schreibzugriff ist per Default AUS (read-only). Tester muessen ihn bewusst
  // freischalten, erst dann erscheinen ueberhaupt Loeschknoepfe. Der Schalter wird nie
  // gespeichert: bei jedem Start steht er auf Nur-Lesen (writegate.test.mjs).
  let canWrite = $state(false);
  // Kippschalter: Einschalten nur nach Rückfrage im Fenster; Ausschalten sofort.
  let askCanWrite = $state(false);
  function toggleCanWrite() {
    if (canWriteToggle(canWrite) === 'ask') askCanWrite = true;
    else { canWrite = false; confirmAll = false; }
  }
  let toast = $state('');
  let confirmAll = $state(false);
  let clearingAll = $state(false);

  // Neuer Stand einer Karte nach dem Löschen; ohne Bericht (abgelehnt) bleibt sie.
  function applyClear(name: string, report: EcuReport | null) {
    if (report) reports = reports.map(r => r.name === name ? report : r);
  }

  // Die Karte, wie sie gerade angezeigt wird (mit gelesenen Zeitangaben): Das Backend löscht
  // nur, was sie zeigt, und nimmt ihre Zeitangaben in den Befund. Als schlichte Kopie,
  // nicht als Proxy des Zustands.
  function cardOf(name: string): EcuReport {
    const card = reports.find(r => r.name === name);
    if (!card) throw `Karte ${name} fehlt`;
    return $state.snapshot(card);
  }

  let clearingOne = $state(false);
  async function clearOne(name: string, confirmSafety: boolean): Promise<void> {
    if (needSettings()) return;
    if (ovmsBusy) return;
    clearingOne = true;
    try {
      const res = await api.clearDtc(c.host, c.password, name, confirmSafety, cardOf(name));
      applyClear(name, res.report);
      toast = clearMessage(res);
    } catch (e) {
      toast = `Löschen fehlgeschlagen: ${e}`;
    } finally {
      clearingOne = false;
    }
  }
  // Jede OVMS-Abfrage zählt, auch Reifendruck, Zellwerte und die Verbindungstests (beim Start
  // und im Einstellungsdialog): nie zwei SSH-Sitzungen parallel. Gesperrt ist genau dann, wenn
  // die Ladeanzeige einen Text hat, so zeigt jede Sperre auch, was gerade läuft.
  let settingsTesting = $state(false);
  const activity = $derived(busyText({
    reading: loading, clearingAll, clearingOne, times: timesFor !== null, tyres: tyreLoading,
    cells: cellsLoading, charge: chargeLoading, status: statusLoading, connecting: c.checking || settingsTesting,
  }));
  const ovmsBusy = $derived(activity !== null);
  // "Alle Fehler löschen" überspringt sicherheitsrelevante Module (nur einzeln, mit
  // zweiter Rückfrage) und nennt sie in der Abschlussmeldung. Alle übrigen Module gehen in
  // EINER SSH-Sitzung (clear_all), nicht je Modul eine Anmeldung.
  const allPlan = $derived(clearAllPlan(reports));
  async function clearAll() {
    if (needSettings()) return;
    if (ovmsBusy) return;
    clearingAll = true;
    confirmAll = false;
    const plan = allPlan;
    try {
      const out = await api.clearAll(c.host, c.password, plan.names.map(cardOf));
      for (const r of out.results) applyClear(r.name, r.report);
      toast = clearSummary(out, plan);
    } catch (e) {
      toast = `Löschen fehlgeschlagen: ${e}`;
    } finally {
      clearingAll = false; confirmAll = false;
    }
  }
</script>

<div inert={notice !== 'done'}>
<ConnectionBar {connected} host={c.host} checking={c.checking} checked={c.checked} error={c.error} />
<SpeechBubble text={bubble} />
<!-- Sichtbar, sobald eine Status-Sitzung gelaufen ist, und immer, wenn "Alle Fehler löschen"
     etwas zu tun hat. -->
{#if status || (canWrite && allPlan.names.length > 0)}
  <Dashboard {status} stale={!connected} {canWrite} plan={allPlan} busy={ovmsBusy} onRefresh={refreshStatus}
    onClearAll={() => confirmAll = true} />
{/if}
<div class="actions">
  <!-- Feste Knopftexte: was gerade läuft, zeigt die Ladeanzeige, und die Leiste springt nicht. -->
  <button class="btn p" onclick={readAll} disabled={ovmsBusy}>Fehler auslesen</button>
  <button class="btn s" onclick={readTyres} disabled={ovmsBusy}>Reifendruck</button>
  <button class="btn s" onclick={readCells} disabled={ovmsBusy}>HV-Akku</button>
  <button class="btn s" onclick={readCharge} disabled={ovmsBusy}>Ladevorgänge</button>
  <button class="btn s" onclick={() => settingsOpen = true}>Einstellungen</button>
  <!-- Kippschalter, per Tastatur bedienbar (Leertaste, Enter). Links Nur-Lesen, rechts
       CAN-Write; eingeschaltet in Warnfarbe. -->
  <button type="button" class="cw" class:on={canWrite} role="switch" aria-checked={canWrite}
    aria-label="CAN-Write" title="Schreibzugriff (Löschen). Bei jedem Start aus (Nur-Lesen)."
    onclick={toggleCanWrite}>
    <span class="side ro">Nur-Lesen</span>
    <span class="track" aria-hidden="true"><span class="knob"></span></span>
    <span class="side rw">CAN-Write</span>
  </button>
</div>
{#if canWrite && confirmAll && allPlan.names.length > 0}
  <ConfirmDialog question={clearAllQuestion(allPlan)} danger disabled={ovmsBusy}
    onConfirm={clearAll} onCancel={() => confirmAll = false} />
{/if}
{#if askCanWrite}
  <ConfirmDialog question={CAN_WRITE_QUESTION}
    onConfirm={() => { canWrite = true; askCanWrite = false; }} onCancel={() => askCanWrite = false} />
{/if}
{#if toast}<button type="button" class="toast" onclick={() => toast = ''}>{toast}</button>{/if}
{#if tyre || cells}
  <div class="list">
    {#if tyre}<TyreCard report={tyre} />{/if}
    {#if cells}<CellCard report={cells} />{/if}
  </div>
{/if}
{#if charge && (charge.sessions.length > 0 || charge.fetch || charge.problems.length > 0)}
  <div class="list"><ChargeCard out={charge} /></div>
{/if}
<div class="list">
  {#each reports as r}
    <EcuCard ecu={r} onClear={canWrite ? clearOne : undefined} onTimes={readTimes}
      {ovmsBusy} />
  {/each}
</div>
<SettingsDialog bind:open={settingsOpen} bind:testing={settingsTesting} busy={ovmsBusy} host={c.host} />
<!-- Schwebt über allem (auch über dem Einstellungsdialog) und schiebt nichts im Layout. Neue
     Abfrage, neuer Zähler: {#key} baut die Anzeige je Text neu auf. -->
{#if activity}{#key activity}<Busy text={activity} />{/key}{/if}
<!-- Ansage für Screenreader: die Region steht immer im DOM, nur ihr Inhalt wechselt. Eine
     Live-Region, die zusammen mit ihrem Text eingefügt wird, sagen sie meist nicht an. -->
<div class="sr-only" role="status" aria-live="polite">{activity ?? ''}</div>
<div class="busyspace" aria-hidden="true"></div>
</div>
{#if notice === 'open'}<StartNotice onAck={ackNotice} onQuit={quitNotice} />{/if}

<style>
  .actions { display:flex; gap:10px; padding:14px 18px; flex-wrap:wrap; align-items:center; }
  .btn { border:none; border-radius:10px; padding:9px 14px; font-weight:700; font-size:13px; cursor:pointer; }
  .btn.p { background:var(--accent-area); color:#fff; } .btn.s { background:#eaf0f8; color:#38455c; }
  /* Kippschalter: die gültige Seite ist kräftig beschriftet; CAN-Write an färbt Bahn und Wort
     in Warnfarbe (Bahn als Fläche wie die Warnstufe der Zellbalken, --warn ist Schriftfarbe). */
  .cw { margin-left:auto; display:flex; align-items:center; gap:8px; padding:6px 4px; border:none; border-radius:10px; background:none; font:inherit; font-size:12px; cursor:pointer; user-select:none; }
  .cw:focus-visible { outline:2px solid var(--accent); outline-offset:2px; }
  .cw .side { font-weight:600; color:var(--muted); }
  .cw:not(.on) .ro { font-weight:700; color:var(--text); }
  .cw.on .rw { font-weight:700; color:var(--warn); }
  .track { position:relative; flex:none; width:36px; height:20px; border-radius:10px; background:#cfd6e2; transition:background .15s; }
  .knob { position:absolute; top:2px; left:2px; width:16px; height:16px; border-radius:50%; background:#fff; box-shadow:0 1px 2px #1b2a4a40; transition:transform .15s; }
  .cw.on .track { background:#eda100; }
  .cw.on .knob { transform:translateX(16px); }
  @media (prefers-reduced-motion: reduce) { .track, .knob { transition:none; } }
  .toast { margin:0 18px 8px; padding:8px 12px; border-radius:10px; background:#eef1f6; color:#45536e; font-size:12.5px; font-weight:600; cursor:pointer; }
  .list { padding:4px 18px 18px; display:flex; flex-direction:column; gap:10px; }
  /* Bei schmalem Fenster steht die Ladeanzeige unten (Busy.svelte, gleiche Breite 1100px).
     Der Platz dafür ist immer da, damit die letzte Karte nie darunter verschwindet und nichts
     springt, wenn die Anzeige kommt. */
  .busyspace { height: 0; }
  .sr-only { position: absolute; width: 1px; height: 1px; margin: -1px; padding: 0; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; border: 0; }
  @media (max-width: 1100px) { .busyspace { height: 72px; } }
</style>
