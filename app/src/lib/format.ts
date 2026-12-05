import type { EcuReport, RdksState, TimeInfo, Times, TimesResult, TyreReport, TyreSource, Wheel } from './types';

// Geschuetztes Leerzeichen: "79 328 km" bricht weder in der Zahl noch vor der Einheit um.
const NB = String.fromCharCode(0xa0);

/** Kilometerstand mit Tausendergruppen, z.B. "79 328 km". */
export function formatKm(km: number): string {
  const digits = String(Math.round(km)).replace(/\B(?=(\d{3})+(?!\d))/g, NB);
  return `${digits}${NB}km`;
}

function cycles(env: TimeInfo): string {
  if (env.cycles_saturated) return 'vor 255 oder mehr Fahrzyklen';
  if (env.cycles_since_last === 0) return 'im laufenden Fahrzyklus';
  if (env.cycles_since_last === 1) return 'vor 1 Fahrzyklus';
  return `vor ${env.cycles_since_last} Fahrzyklen`;
}

/** Zeitangaben eines Fehlers als eine Zeile: Häufigkeit, km, Fahrzyklen, Sensor. Die
 *  Kilometer sind nur auf 16 km genau gespeichert, daher „ca.“. */
export function timesLine(env: TimeInfo): string {
  const parts = [
    `${env.count}× aufgetreten`,
    `zuerst bei ca. ${formatKm(env.first_km)}`,
    `zuletzt bei ca. ${formatKm(env.last_km)}`,
    cycles(env),
  ];
  if (env.sensor_id) parts.push(`Sensor ${env.sensor_id}${env.wheel ? ` (${env.wheel})` : ''}`);
  if (env.extra_raw) parts.push(`Zusatz ${env.extra_raw}`);
  return parts.join(' · ');
}

/** Tooltip mit den Rohwerten, deren Bedeutung offen ist. */
export function timesTitle(env: TimeInfo): string {
  const lead = env.lead_raw.toString(16).toUpperCase().padStart(2, '0');
  const more = env.more_raw ? `. Weitere Datensätze roh: ${env.more_raw}` : '';
  return `Zeitangaben laut Steuergerät. Erstes Byte roh: ${lead} (Bedeutung unbekannt)${more}`;
}

/** Ergebnis der Zeitabfrage eines Fehlers als Text, auch wenn nichts gelesen wurde. */
export function timesText(t: Times): string {
  switch (t.kind) {
    case 'Stored': return timesLine(t.value);
    case 'NotStored': return 'Keine Zeitangaben gespeichert.';
    case 'Missing': return 'Zeitangaben nicht gelesen (keine Antwort).';
    case 'Rejected': {
      const nrc = t.value.toString(16).toUpperCase().padStart(2, '0');
      return `Zeitangaben vom Steuergerät abgelehnt (NRC 0x${nrc}).`;
    }
    case 'Unreadable':
      return t.value ? `Zeitangaben nicht deutbar, roh: ${t.value}` : 'Zeitangaben nicht deutbar (leere Antwort).';
  }
}

/** Mindestens ein Fehler der Karte hat gelesene Zeitangaben (dann die Fußzeile zeigen). */
export function hasStoredTimes(ecu: EcuReport): boolean {
  return ecu.faults.some(f => f.times?.kind === 'Stored');
}

/** Setzt das Ergebnis einer Zeitabfrage in die Karte ein (neues Objekt). Die Abfrage liest
 *  die Fehler nicht neu: Fehlerliste und Zustand bleiben, jeder Fehler bekommt die Antwort
 *  zu seinem Code (`dtcs[i]` gehört zu `out.times[i]`), sonst behält er, was er hatte. */
export function withTimes(ecu: EcuReport, dtcs: string[], out: TimesResult): EcuReport {
  const byCode = new Map<string, Times>();
  dtcs.forEach((d, i) => { const t = out.times[i]; if (t) byCode.set(d, t); });
  return {
    ...ecu,
    times_note: out.note,
    faults: ecu.faults.map(f => {
      const t = byCode.get(f.dtc_hex);
      return t ? { ...f, times: t } : f;
    }),
  };
}

/** Fußzeile unter Zeitangaben. */
export const TIMES_FOOTER =
  'Datum und Uhrzeit speichern die Steuergeräte nicht, nur den Kilometerstand (auf 16 km genau).';

/** Erklärung am gesperrten Knopf "Zeitangaben lesen" der KWP-Module: Der experimentelle
 *  Mitschnitt ist vorübergehend aus (Sicherheitsrunde S7), das Backend lehnt ihn ab. */
export const KWP_TIMES_OFF =
  'Vorübergehend aus: Bei diesem Modul gehen Zeitangaben nur über einen experimentellen ' +
  'Mitschnitt, und der ließ das OVMS am 26.09. neu starten.';

/** Bedienhinweis nur, wenn das Modul nicht antwortet oder der Bus schläft. */
export function visibleHint(ecu: EcuReport): string | null {
  const silent = ecu.state.kind === 'NoResponse' || ecu.state.kind === 'Asleep';
  return silent ? ecu.hint : null;
}


/** Symbole der Steuergeräte-Karten, Schlüssel = `icon` aus ecus.json. */
const ECU_ICONS: Record<string, string> = {
  battery: '🔋', gear: '⚙️', plug: '🔌', tyre: '🛞', radio: '📻', gauge: '🎛️', shift: '🕹️',
  climate: '❄️', hv: '⚡', body: '🚗', brake: '🛑', steering: '↔️', airbag: '🛡️',
};

/** Symbol zu einem `icon`-Schlüssel, bei unbekanntem Schlüssel ein Fragezeichen. */
export function ecuIcon(icon: string): string {
  return ECU_ICONS[icon] ?? '❓';
}

/** Druck in bar mit zwei Nachkommastellen, z.B. "2,55 bar". Gerundet wird auf ganze kPa
 *  (0,01 bar), damit 217,5 kPa als 2,18 und nicht je nach Gleitkomma als 2,17 erscheinen. */
export function formatBar(kpa: number): string {
  return `${(Math.round(kpa) / 100).toFixed(2).replace('.', ',')}${NB}bar`;
}

const RDKS_STATE_TEXT: Record<RdksState, string> = {
  Normal: 'normal',
  Fault: 'Störung, Warnlampe angefordert',
  FaultNoLamp: 'Störung gemeldet, keine Warnlampe',
  PressureLoss: 'Druckverlust, Warnlampe angefordert',
  Startup: 'Hochlauf',
  // v.e.on steht vielleicht erst bei Fahrbereitschaft auf yes (doc/rdks_451.md).
  IgnitionOff: 'Zündung aus oder nicht fahrbereit',
  IgnitionUnknown: 'Zündzustand unbekannt (Metrik v.e.on fehlt)',
  // Bei Zündung an sendet das RDKS jede Sekunde; fehlt der Frame, läuft das RE-Werkzeug nicht.
  NoFrame: 'keine RDKS-Botschaft empfangen (Plugin tpms451 geladen?)',
  Unavailable: 'vorübergehend nicht verfügbar (meist nach langer Standzeit)',
  Unknown: 'nicht deutbar (Rohframe im Tooltip)',
};

/** RDKS-Zustand als Text für die Zeile über den Rädern. */
export function rdksStateText(state: RdksState): string {
  return RDKS_STATE_TEXT[state];
}

/** Zustandszeile der Reifendruck-Karte. Ohne sichere Zündung hängt sie "letzter bekannter
 *  Stand" nur an, wenn mindestens ein Rad einen solchen Wert hat. */
export function tyreStateText(report: TyreReport): string {
  const text = rdksStateText(report.state);
  const offline = report.state === 'IgnitionOff' || report.state === 'IgnitionUnknown';
  const lastKnown = report.wheels.some(w => w.source === 'LastKnown');
  return offline && lastKnown ? `${text}: letzter bekannter Stand` : text;
}

/** Farbe der Zustandszeile: ok (normal), bad (Störung oder Druckverlust), muted (sonst,
 *  auch "nicht verfügbar" und "nicht deutbar": grün steht nur für den Normalbetrieb). */
export function rdksStateTone(state: RdksState): 'ok' | 'bad' | 'muted' {
  switch (state) {
    case 'Normal': return 'ok';
    case 'Fault': case 'FaultNoLamp': case 'PressureLoss': return 'bad';
    default: return 'muted';
  }
}

const TYRE_SOURCE_TEXT: Record<TyreSource, string> = {
  Current: 'aktuell',
  LastKnown: 'letzter bekannter Wert',
  NoSignal: 'noch kein Signal (Sensoren senden erst beim Fahren)',
  NoValue: 'kein gespeicherter Wert',
};

/** Herkunft des Drucks eines Rades. */
export function tyreSourceText(source: TyreSource): string {
  return TYRE_SOURCE_TEXT[source];
}

/** Hinweis auf der Reifendruck-Karte (Sicherheitsrunde S5); derselbe Satz steht im Kopf
 *  des Plugins ovms-plugin/tpms451.js. */
export const TYRE_DISCLAIMER =
  'Die Anzeige ersetzt nicht die Reifendruckkontrolle des Fahrzeugs. Maßgeblich ist die ' +
  'Warnlampe im Kombiinstrument.';

/** Druck eines Rades oder ausdrücklich kein Wert. */
export function wheelValue(w: Wheel): string {
  return w.kpa !== null ? formatBar(w.kpa) : 'kein Wert';
}

/** Tooltip mit dem Rohframe der RDKS-Botschaft. */
export function tyreFrameTitle(frame: string | null): string {
  return frame
    ? `Letzter 0x2FF-Frame (TPM_A1): ${frame}`
    : 'Kein 0x2FF-Frame im OVMS (RE-Werkzeug aus oder Plugin tpms451 nicht geladen).';
}
