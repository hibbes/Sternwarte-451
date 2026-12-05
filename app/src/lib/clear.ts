// Löschen und seine Rückfragen, ohne Oberfläche testbar.
import type { ClearResult, ClearAllResult } from './types';

/** Was "Alle Fehler löschen" tut: welche Module es löscht (Reihenfolge der Karten), wie
 *  viele Fehler das sind, und welche Module mit Fehlern es überspringt. */
export interface ClearAllPlan {
  names: string[];
  faults: number;
  /** Sicherheitsrelevant: nur einzeln und mit zweiter Rückfrage löschbar. */
  safety: string[];
  /** Nur lesend (Airbag): gar nicht löschbar. */
  readOnly: string[];
}

/** Die Karte, soweit der Löschlauf sie braucht. */
interface ClearCard { name: string; faults: unknown[]; safety: boolean; read_only: boolean; }

/** Hat die Karte einen Löschknopf? Nur mit Fehlern und nie bei Nur-Lese-Modulen. */
export function clearable(c: ClearCard): boolean {
  return c.faults.length > 0 && !c.read_only;
}

/** Plan für "Alle Fehler löschen": Module mit Fehlern, außer den sicherheitsrelevanten
 *  und den Nur-Lese-Modulen. */
export function clearAllPlan(cards: ClearCard[]): ClearAllPlan {
  const plan: ClearAllPlan = { names: [], faults: 0, safety: [], readOnly: [] };
  for (const c of cards) {
    if (c.faults.length === 0) continue;
    if (c.read_only) { plan.readOnly.push(c.name); continue; }
    if (c.safety) { plan.safety.push(c.name); continue; }
    plan.names.push(c.name);
    plan.faults += c.faults.length;
  }
  return plan;
}

/** Umfang von "Alle Fehler löschen" neben dem Knopf, z.B. "6 Fehler in 4 Modulen". */
export function clearAllCount(plan: ClearAllPlan): string {
  const n = plan.names.length;
  return `${plan.faults} Fehler in ${n} ${n === 1 ? 'Modul' : 'Modulen'}`;
}

/** Hinweis auf den Löschweg an einer Karte mit Fehlern, solange CAN-Write aus ist. */
export const CLEAR_HINT = 'Löschen: oben den Schalter CAN-Write einschalten.';

/** Zeigt die Karte den Hinweis auf den Löschweg? Nur mit löschbaren Fehlern (nie beim
 *  Airbag, der nur lesend ist) und nur, solange CAN-Write aus ist. */
export function showClearHint(c: ClearCard, canWrite: boolean): boolean {
  return !canWrite && clearable(c);
}

/** Ordner einer Datei (Pfad bis zum letzten / oder \\). */
function folderOf(path: string): string {
  return path.replace(/[\\/][^\\/]*$/, '');
}

/** Aufzählung "A", "A und B", "A, B und C". */
function listing(names: string[]): string {
  return names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} und ${names[names.length - 1]}`;
}

/** Meldung nach dem Löschen eines Moduls, mit dem Pfad des Befunds, falls einer
 *  gespeichert wurde (das Backend nennt ihn nur in `befund`). */
export function clearMessage(res: ClearResult): string {
  return res.befund ? `${res.message} Befund gespeichert: ${res.befund}.` : res.message;
}

/** Hinweis nach "Alle Fehler löschen" (eine Sitzung für alle Module): Ergebnis oder der
 *  Grund, warum nichts gelöscht wurde, die Gründe der Fehlschläge, die übersprungenen
 *  Module und wo die Befunde liegen. */
export function clearSummary(
  out: ClearAllResult,
  skipped: { safety: string[]; readOnly?: string[] } = { safety: [] },
): string {
  const ok = out.results.filter(r => r.ok).length;
  const failed = out.results.length - ok;
  const head = out.error ? out.error
    : ok + failed === 0 ? 'Nichts gelöscht.'
    : `Löschen fertig: ${ok} ok${failed ? `, ${failed} fehlgeschlagen` : ''}.`;
  const notes = [head, ...out.results.filter(r => !r.ok).map(r => r.message)];
  if (skipped.safety.length > 0) {
    notes.push(`${listing(skipped.safety)} übersprungen (sicherheitsrelevant), bitte einzeln löschen.`);
  }
  if (skipped.readOnly?.length) {
    notes.push(`${listing(skipped.readOnly)} übersprungen (nur lesend, nicht löschbar).`);
  }
  const befunde = out.results.flatMap(r => (r.befund ? [r.befund] : []));
  if (befunde.length === 1) notes.push(`Befund gespeichert: ${befunde[0]}.`);
  if (befunde.length > 1) notes.push(`Befunde gespeichert in ${folderOf(befunde[0])}.`);
  return notes.join(' ');
}

/** Inhalt eines Rückfragedialogs: Frage (Titel), Erläuterung und Beschriftung des
 *  Bestätigungsknopfs. Der andere Knopf heißt immer "Abbrechen" und hat den Fokus. */
export interface Question { title: string; body: string; confirm: string; }

const CLEAR_BODY = 'Löschen behebt keinen Fehler. Besteht die Ursache fort, kommt der Eintrag '
  + 'wieder. Kilometerstand, Häufigkeit und Zeitangaben, die eine Werkstatt braucht, gehen '
  + 'verloren (vorher wird ein Befund gespeichert). Nur am eigenen Fahrzeug oder mit Zustimmung '
  + 'des Eigentümers.';

/** Stufe 1, vor jedem Löschen eines Moduls. */
export function clearQuestion(device: string): Question {
  return { title: `Fehlerspeicher von ${device} löschen?`, body: CLEAR_BODY, confirm: 'Ja, löschen' };
}

/** Stufe 2, zusätzlich bei sicherheitsrelevanten Modulen. */
export function safetyQuestion(device: string): Question {
  return {
    title: `${device} ist sicherheitsrelevant.`,
    body: 'Einträge hier sollten in einer Fachwerkstatt geklärt werden, bevor sie gelöscht '
      + 'werden. Trotzdem löschen?',
    confirm: 'Ja, trotzdem löschen',
  };
}

/** Rückfrage vor "Alle Fehler löschen": die Module, die gelöscht werden, und die, die der
 *  Lauf überspringt. */
export function clearAllQuestion(plan: ClearAllPlan): Question {
  const skipped = [
    ...plan.safety.map(n => `${n} (sicherheitsrelevant, bitte einzeln löschen)`),
    ...plan.readOnly.map(n => `${n} (nur lesend)`),
  ];
  const note = skipped.length ? ` Übersprungen werden ${listing(skipped)}.` : '';
  return {
    title: `Fehlerspeicher von ${listing(plan.names)} löschen?`,
    body: CLEAR_BODY + note,
    confirm: 'Ja, alle',
  };
}

/** Sperrzeit eines Bestätigungsknopfs nach dem Öffnen seines Dialogs, in ms. Länger als
 *  der Abstand der Klicks eines Doppelklicks, kürzer als das Lesen der Frage. */
export const CONFIRM_ARM_MS = 500;

/** Zählt ein Klick auf den Bestätigungsknopf? `detail` ist die Klickzahl des Ereignisses
 *  (0 bei Tastatur und el.click()), `pressedAfterOpenMs` die Zeit zwischen dem Öffnen des
 *  Dialogs und dem Druck auf diesen Knopf (null ohne Druck, etwa bei Tastatur). Der zweite
 *  Klick eines Doppelklicks zählt nie, ebenso ein Druck kurz nach dem Öffnen: Er gehört zu
 *  dem Klick, der den Dialog geöffnet hat (Stufe 2 erscheint an der Stelle von Stufe 1). */
export function confirmCounts(detail: number, pressedAfterOpenMs: number | null): boolean {
  if (detail > 1) return false;
  return pressedAfterOpenMs === null || pressedAfterOpenMs >= CONFIRM_ARM_MS;
}

/** Rückfrage beim Einschalten von CAN-Write. */
export const CAN_WRITE_QUESTION: Question = {
  title: 'CAN-Write einschalten?',
  body: 'Schreibzugriff: Die App kann dann Fehlerspeicher löschen. Nur am stehenden Fahrzeug. '
    + 'Beim nächsten Start steht der Schalter wieder auf Nur-Lesen.',
  confirm: 'Einschalten',
};

/** Druck auf den Kippschalter Nur-Lesen / CAN-Write: Einschalten erst nach der Rückfrage
 *  CAN_WRITE_QUESTION ('ask'), Ausschalten sofort ('off'). */
export function canWriteToggle(canWrite: boolean): 'ask' | 'off' {
  return canWrite ? 'off' : 'ask';
}

/** Schritt der Löschrückfrage einer Karte: keine, Stufe 1, Stufe 2. */
export type ClearStep = 'idle' | 'ask' | 'safety';

/** Nach "Ja" in einer Rückfrage: bei Sicherheitsmodulen erst zur Stufe 2, sonst löschen;
 *  confirmSafety nur, wenn Stufe 2 bestätigt ist. */
export function afterYes(step: ClearStep, safety: boolean):
  { step: ClearStep } | { clear: true; confirmSafety: boolean } {
  if (step === 'ask' && safety) return { step: 'safety' };
  return { clear: true, confirmSafety: step === 'safety' };
}
