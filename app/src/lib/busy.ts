// Reine Logik der Ladeanzeige (Busy.svelte): welcher Text während welcher OVMS-Abfrage
// steht und wie der Sekundenzähler aussieht.

// Geschütztes Leerzeichen: "23 s" bricht nicht zwischen Zahl und Einheit um.
const NB = String.fromCharCode(0xa0);

/** Vergangene Zeit als Zähler: unter einer Minute "23 s", danach "1:05 min". Negative
 *  oder ungültige Werte ergeben "0 s". */
export function formatElapsed(ms: number): string {
  const total = Number.isFinite(ms) && ms > 0 ? Math.floor(ms / 1000) : 0;
  if (total < 60) return `${total}${NB}s`;
  const min = Math.floor(total / 60);
  const sec = String(total % 60).padStart(2, '0');
  return `${min}:${sec}${NB}min`;
}

/** Welche OVMS-Abfrage gerade läuft (Schalter der Seite). */
export interface BusyFlags {
  reading: boolean;
  clearingAll: boolean;
  clearingOne: boolean;
  times: boolean;
  tyres: boolean;
  /** Zellwerte des Hochvoltakkus. */
  cells: boolean;
  /** Ladevorgänge vom OVMS holen. */
  charge: boolean;
  /** Fahrzeugstatus fürs Dashboard (Knopf "Aktualisieren"). */
  status: boolean;
  /** Verbindungstest beim Start oder im Einstellungsdialog. */
  connecting: boolean;
}

/** Text der Ladeanzeige, oder null, wenn keine Abfrage läuft. Es läuft nie mehr als eine
 *  Abfrage zur Zeit; falls doch mehrere Schalter stehen, gilt die Reihenfolge hier. */
export function busyText(f: BusyFlags): string | null {
  if (f.reading) return 'Lese Steuergeräte …';
  if (f.clearingAll) return 'Lösche alle Fehlerspeicher …';
  if (f.clearingOne) return 'Lösche Fehlerspeicher …';
  if (f.times) return 'Lese Zeitangaben …';
  if (f.tyres) return 'Lese Reifendruck …';
  if (f.cells) return 'Lese Zellwerte …';
  if (f.charge) return 'Hole Ladevorgänge …';
  if (f.status) return 'Lese Fahrzeugstatus …';
  if (f.connecting) return 'Prüfe Verbindung …';
  return null;
}
