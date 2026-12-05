// Reine Logik der ehrlichen Anzeige: Sprechblase, Verbindungsleiste, Klartext zum
// Verbindungstest und die Kacheln des Dashboards (Dashboard.svelte). Ohne Svelte, getestet in
// status.test.mjs. Gegenstück im Backend: core/src/status.rs (StatusReport, ConnError).
// Grundsatz: keine Entwarnung ohne Antwort. "Alles sauber" steht nur, wenn alle Karten eine
// Antwort belegen, "verbunden" nur, solange die jüngste Sitzung eine Antwort des OVMS brachte.
import type { CellReport, ConnError, ConnErrorKind, EcuState, StatusReport } from './types';

// Geschütztes Leerzeichen: "98,3 %" und "12 345 km" brechen nicht um.
const NB = String.fromCharCode(0xa0);

/** Eine Steuergeräte-Karte, soweit Sprechblase und Verbindungsleiste sie brauchen. */
interface Card { state: EcuState; faults: unknown[]; }

/** Die Karte belegt keine Antwort ihres Steuergeräts: schläft, keine Antwort, abgelehnt
 *  (NRC) oder die Sitzung ist gescheitert (Error). */
export function silentCard(c: Card): boolean {
  return c.state.kind !== 'Ok' && c.state.kind !== 'Faults';
}

export const BUBBLE_IDLE = 'Drück auf Auslesen, dann schaue ich nach.';
export const BUBBLE_NO_OVMS = 'Ich erreiche das OVMS nicht.';
export const BUBBLE_CLEAN = 'Alles sauber, kein Eintrag.';
/** Zusatz, wenn mindestens ein Steuergerät meldet, dass der Bus schläft. */
export const BUBBLE_ASLEEP = 'Mein CAN-Bus schläft, schalte die Zündung ein und lies noch einmal aus.';

/** "1 Steuergerät hat" oder "3 Steuergeräte haben". */
function devicesHave(n: number): string {
  return n === 1 ? '1 Steuergerät hat' : `${n} Steuergeräte haben`;
}

/** Text der Sprechblase nach dem Auslesen. "Alles sauber" nur, wenn alle Karten geantwortet
 *  haben; scheitert die Sitzung für alle Karten, sagt sie das; sonst nennt sie, wie viele
 *  Steuergeräte nicht geantwortet haben. */
export function bubbleText(reports: Card[]): string {
  if (reports.length === 0) return BUBBLE_IDLE;
  if (reports.every(r => r.state.kind === 'Error')) return BUBBLE_NO_OVMS;
  const faults = reports.reduce((n, r) => n + r.faults.length, 0);
  const quiet = reports.filter(silentCard).length;
  if (faults > 0) {
    const head = `Ich hab ${faults} ${faults === 1 ? 'Sache' : 'Sachen'} auf dem Herzen.`;
    return quiet > 0 ? `${head} ${devicesHave(quiet)} nicht geantwortet.` : head;
  }
  if (quiet === 0) return BUBBLE_CLEAN;
  // Hat keines geantwortet, gibt es auch kein "Kein Fehler gefunden".
  const head = quiet < reports.length ? `Kein Fehler gefunden, aber ${devicesHave(quiet)} nicht geantwortet.`
    : quiet === 1 ? 'Das Steuergerät hat nicht geantwortet.'
    : `Keines der ${quiet} Steuergeräte hat geantwortet.`;
  return reports.some(r => r.state.kind === 'Asleep') ? `${head} ${BUBBLE_ASLEEP}` : head;
}

/** Verbindungszustand nach einer Sitzung. Die jüngste Sitzung entscheidet: "verbunden"
 *  steht nur, solange die letzte Sitzung eine Antwort des OVMS brachte (Verbindungstest,
 *  Fahrzeugstatus, eine Karte, Reifendruck oder HV-Akku mit Antwort). Scheitert eine spätere
 *  Sitzung, gilt das, auch wenn ältere Karten noch zu sehen sind. */
export interface ConnUpdate { ok: boolean; error: ConnError | null; }

/** Was "Fehler auslesen" über die Verbindung belegt. Eine Steuergeräte-Karte in einem Zustand
 *  außer Error ist eine Antwort des OVMS: verbunden. Lauter Error-Karten: die Sitzung ist
 *  gescheitert. Ihren Grund ordnet das Backend für Karten nicht ein; die Meldung der ersten
 *  Karte (die Zeile von ssh) wird Other, außer sie gleicht wörtlich dem zuletzt
 *  eingeordneten Fehler (`prev`): dieselbe Zeile, dieselbe Ursache. Ohne Karten: null,
 *  nichts belegt. */
export function connFromCards(reports: Card[], prev: ConnError | null = null): ConnUpdate | null {
  if (reports.length === 0) return null;
  if (reports.some(r => r.state.kind !== 'Error')) return { ok: true, error: null };
  const s = reports[0].state;
  const detail = s.kind === 'Error' ? s.value : '';
  if (prev && prev.detail === detail) return { ok: false, error: prev };
  return { ok: false, error: { kind: 'Other', detail } };
}

const REASONS: Partial<Record<ConnErrorKind, string>> = {
  NameNotResolved: 'Name nicht auflösbar',
  // Die Art fasst Zeitüberschreitung beim Verbinden, keine Route, Netz nicht erreichbar und
  // abgewiesen zusammen. Meist liegt es am OVMS (aus, schläft, anderes WLAN); "abgewiesen"
  // bekommt einen eigenen Text (REFUSED).
  Unreachable: 'keine Antwort im Netz',
  AuthFailed: 'Anmeldung abgelehnt',
  Timeout: 'Zeitüberschreitung',
  SshMissing: 'ssh oder sshpass fehlt',
};

/** "Connection refused": Das Gerät unter der Adresse antwortet, nimmt aber kein SSH an (SSH
 *  am OVMS aus, oder die Adresse gehört einem anderen Gerät). */
const REFUSED = /connection refused/i;
const REFUSED_REASON = 'Gerät lehnt SSH ab';

/** Kurzer Grund für Verbindungsleiste, Einstellungsdialog und Dashboard. null ohne bekannte
 *  Ursache (Art Other, unbekannte Art oder kein Fehler): dann steht kein erfundener Grund
 *  da, nur die Zeile von ssh (Tooltip der Leiste, Zeile im Dialog). */
export function connReason(error: ConnError | null): string | null {
  if (!error) return null;
  if (error.kind === 'Unreachable' && REFUSED.test(error.detail)) return REFUSED_REASON;
  return REASONS[error.kind] ?? null;
}

/** Zustand der Verbindungsleiste. */
export interface BarState {
  connected: boolean; checking: boolean; checked: boolean; host: string; error: ConnError | null;
}

/** Text der Verbindungsleiste; der Host kommt aus der Konfiguration. */
export function connLabel(s: BarState): string {
  if (s.connected) return `OVMS verbunden (${s.host})`;
  if (s.checking) return `prüfe Verbindung (${s.host}) …`;
  if (!s.checked) return 'nicht verbunden';
  const why = connReason(s.error);
  return why ? `OVMS nicht erreichbar: ${why} (${s.host})` : `OVMS nicht erreichbar (${s.host})`;
}

/** Ein Name, den unter Linux nur nss-mdns (Avahi) auflöst. */
export function isLocalName(host: string): boolean {
  return /\.local\.?$/i.test(host.trim());
}

export const MDNS_HINT =
  'Unter Linux braucht die Namensauflösung von .local-Namen nss-mdns (Avahi), sonst die Adresse eintragen.';

/** Meldung im Einstellungsdialog, wenn noch kein Host eingetragen ist. */
export const HOST_MISSING = 'Erst Name oder Adresse des OVMS eintragen.';

/** Platzhalter im Feld Host: kein Name aus einem echten Netz. */
export const HOST_PLACEHOLDER = 'Name oder Adresse des OVMS, z. B. ovms.local';

const ADVICE: Partial<Record<ConnErrorKind, string>> = {
  Unreachable: 'Ist das OVMS eingeschaltet und im selben Netz?',
  AuthFailed: 'Modul-Passwort prüfen.',
  Timeout: 'Das OVMS hat nicht rechtzeitig geantwortet.',
  SshMissing: 'Auf diesem Rechner ssh und sshpass installieren.',
};
const REFUSED_ADVICE = 'Ist SSH am OVMS eingeschaltet, und gehört die Adresse zum OVMS?';

/** Ergebnis des Verbindungstests im Einstellungsdialog, in Klartext. Ohne bekannte Ursache
 *  nur "Keine Verbindung"; die Zeile von ssh steht im Dialog darunter. */
export function connTestText(r: StatusReport, host: string): string {
  if (r.reachable) return 'Verbindung steht.';
  const kind = r.error?.kind;
  // ssh oder sshpass fehlt auf diesem Rechner, nicht am OVMS: dort steht kein Host dabei.
  const where = kind === 'SshMissing' ? '' : ` (${host})`;
  const why = connReason(r.error);
  const out = [why ? `Keine Verbindung: ${why}${where}.` : `Keine Verbindung${where}.`];
  if (kind === 'NameNotResolved') {
    if (isLocalName(host)) out.push(MDNS_HINT);
  } else if (why === REFUSED_REASON) {
    out.push(REFUSED_ADVICE);
  } else if (kind && ADVICE[kind]) {
    out.push(ADVICE[kind]);
  }
  return out.join(' ');
}

/** Zeile im Dashboard, wenn die letzte Status-Sitzung keine Antwort brachte: Sie sagt, warum
 *  die Kacheln "kein Wert" zeigen (die Werte werden bewusst geleert, ein alter Stand stünde
 *  sonst wie ein neuer da). null mit Antwort oder ohne Status. */
export function dashNote(s: StatusReport | null): string | null {
  if (!s || s.reachable) return null;
  const why = connReason(s.error);
  return why ? `Fahrzeugstatus nicht gelesen: ${why}.` : 'Fahrzeugstatus nicht gelesen.';
}

/** StatusReport für einen Aufruf, der gar nicht zurückkam (das Backend warf). */
export function failedStatus(e: unknown): StatusReport {
  return {
    reachable: false, error: { kind: 'Other', detail: String(e) },
    soc: null, real_soc: null, soh: null, odometer_km: null, live: null,
  };
}

/** Übernimmt Ladestand und SOH aus den Zellwerten (Knopf "HV-Akku", dieselben Metriken) ins
 *  Dashboard, ohne eigene Sitzung. Ohne Antwort bleibt der Status, wie er war; die
 *  Gesamtkilometer liest nur die Status-Sitzung. */
export function withCells(s: StatusReport | null, c: CellReport): StatusReport | null {
  if (!c.available) return s;
  return {
    reachable: true, error: null,
    soc: c.pack.soc, real_soc: c.pack.real_soc, soh: c.pack.soh,
    odometer_km: s?.odometer_km ?? null, live: c.live,
  };
}

/** Frische-Zeile des Dashboards; null: nichts anzeigen. */
export function freshnessText(live: boolean | null): string | null {
  if (live === true) return 'aktuell';
  if (live === false) return 'Stand der letzten Abfrage, Auto schläft';
  return null;
}

/** Frische-Zeile, wenn die Werte aus einer früheren Sitzung stammen und die jüngste Sitzung
 *  keine Antwort brachte (etwa "Fehler auslesen" nach einem Netzwechsel). */
export const DASH_STALE = 'älterer Stand, das OVMS hat zuletzt nicht geantwortet';

export const NO_VALUE = 'kein Wert';
/** Zusatz an der Gesundheit (SOH) im Dashboard. */
export const SOH_DASH_HINT = 'Schätzung des Batteriesteuergeräts';

// Dieselben Formate wie formatPercent (cells.ts) und formatKm (format.ts); die lib-Module
// importieren einander nicht, weil der Node-Testlauf keine Dateiendungen ergänzt. Ein Test
// prüft, dass beide gleich bleiben.
function pct(p: number): string {
  return `${p.toFixed(1).replace('.', ',')}${NB}%`;
}
function km(x: number): string {
  return `${String(Math.round(x)).replace(/\B(?=(\d{3})+(?!\d))/g, NB)}${NB}km`;
}

/** Zahl oder null (auch NaN und Unendlich gelten als kein Wert). */
function num(x: number | null | undefined): number | null {
  return x === null || x === undefined || !Number.isFinite(x) ? null : x;
}

/** Kacheln des Dashboards als Text. `socMeter` und `sohMeter` sind die Füllstände der
 *  Balken in % (0 bis 100), null ohne Wert (dann kein Balken). */
export interface DashTiles {
  soc: string; realSoc: string; soh: string; km: string; fresh: string | null;
  socMeter: number | null; sohMeter: number | null;
}

/** Kacheln aus dem Fahrzeugstatus. Ohne Status oder ohne Wert steht "kein Wert", nie ein
 *  Strich und nie eine erfundene Zahl. `stale`: Die jüngste Sitzung brachte keine Antwort;
 *  stammen die Werte aus einer früheren, sagt die Frische-Zeile das (DASH_STALE). */
export function dashTiles(s: StatusReport | null, stale = false): DashTiles {
  const soc = num(s?.soc), real = num(s?.real_soc), soh = num(s?.soh), odo = num(s?.odometer_km);
  const meter = (x: number | null) => (x === null ? null : Math.min(100, Math.max(0, x)));
  return {
    soc: soc === null ? NO_VALUE : pct(soc),
    realSoc: real === null ? `echt: ${NO_VALUE}` : `echt ${pct(real)}`,
    soh: soh === null ? NO_VALUE : pct(soh),
    km: odo === null ? NO_VALUE : km(odo),
    fresh: stale && s?.reachable ? DASH_STALE : freshnessText(s?.live ?? null),
    socMeter: meter(soc),
    sohMeter: meter(soh),
  };
}
