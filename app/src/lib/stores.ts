import { writable } from 'svelte/store';
import { invoke } from '@tauri-apps/api/core';
import { DEFAULT_VEHICLE, normalizeVehicle, type Vehicle } from './vehicle';
import { connFromCards, failedStatus } from './status';
import type { ConnError, EcuReport, StatusReport } from './types';
// ok: Die jüngste Sitzung brachte eine Antwort des OVMS (Verbindungstest, Fahrzeugstatus,
// Karten, Reifendruck oder HV-Akku mit Antwort). checking: Startprüfung läuft. checked: eine
// Prüfung oder Sitzung ist gelaufen (ohne ok heißt das: OVMS nicht erreichbar). error: Grund
// der jüngsten gescheiterten Sitzung, null ohne Grund. Der Host ist leer, bis Zugangsdaten
// gespeichert sind: kein Name aus einem echten Netz im Code.
export interface Conn {
  host: string; password: string; ok: boolean; checking: boolean; checked: boolean;
  error: ConnError | null;
}
export const conn = writable<Conn>({ host: '', password: '', ok: false, checking: false, checked: false, error: null });
// Fahrzeugstatus fürs Dashboard: aus dem Verbindungstest beim Start, aus "Aktualisieren"
// oder aus dem Einstellungsdialog; Ladestand und SOH auch aus "HV-Akku" (withCells).
// null: noch keine Status-Sitzung gelaufen.
export const vehicleStatus = writable<StatusReport | null>(null);
export async function loadConn() {
  const c = await invoke<{ host: string; password: string } | null>('load_config');
  if (!c) return;
  conn.set({ ...c, ok: false, checking: true, checked: false, error: null });
  // Beim Start einmal prüfen, damit die Statusanzeige von Anfang an stimmt: EINE SSH-Sitzung
  // (nur Metriken, kein CAN-Senden) liefert Verbindungszustand und Dashboard zugleich.
  let report: StatusReport;
  try {
    report = await invoke<StatusReport>('test_connection', { host: c.host, password: c.password });
  } catch (e) {
    report = failedStatus(e);
  }
  // Nur übernehmen, wenn in der Zwischenzeit niemand andere Zugangsdaten gespeichert hat.
  let applied = false;
  conn.update(v => {
    if (v.host !== c.host || v.password !== c.password || !v.checking) return v;
    applied = true;
    return { ...v, ok: report.reachable, error: report.reachable ? null : report.error, checking: false, checked: true };
  });
  if (applied) vehicleStatus.set(report);
}
/** Ergebnis einer Status-Sitzung ("Aktualisieren"): Dashboard und Verbindungszustand folgen
 *  der jüngsten Antwort, auch wenn sie keine ist. */
export function applyStatus(report: StatusReport) {
  vehicleStatus.set(report);
  conn.update(v => ({ ...v, ok: report.reachable, error: report.reachable ? null : report.error, checked: true }));
}
/** Ergebnis von "Fehler auslesen": Eine Karte mit Antwort belegt die Verbindung, lauter
 *  Error-Karten heißen nicht erreichbar (connFromCards), auch wenn vorher eine Verbindung
 *  bestand. Ohne Karten bleibt alles, wie es war. */
export function applyCards(reports: EcuReport[]) {
  conn.update(v => {
    const u = connFromCards(reports, v.error);
    return u ? { ...v, ...u, checked: true } : v;
  });
}
/** Reifendruck oder HV-Akku mit Antwort (available): belegt die Verbindung. Ohne Antwort
 *  bleibt der Zustand, wie er war; available = false allein beweist keine gescheiterte
 *  Sitzung. */
export function applyAnswer() {
  conn.update(v => ({ ...v, ok: true, error: null, checked: true }));
}
export async function saveConn(host: string, password: string, report: StatusReport) {
  await invoke('save_config', { host, password });
  // saveConn wird erst nach erfolgreichem Verbindungstest aufgerufen, also gilt die
  // Verbindung ab hier als bestätigt (ok: true). Das lässt die Statusanzeige schon
  // nach dem Verbinden leuchten, nicht erst nach dem ersten Auslesen; der Test hat auch
  // den Fahrzeugstatus fürs Dashboard gelesen.
  conn.set({ host, password, ok: true, checking: false, checked: true, error: null });
  vehicleStatus.set(report);
}

// Das eigene Auto (Einstellungen, "Dein smart"): Farben der Ladeanzeige. Eigene Datei
// vehicle.json, nie conn.json. Bis es geladen ist (oder wenn es nicht lesbar ist), fährt
// Mareks Auto, die Voreinstellung.
export const vehicle = writable<Vehicle>({ ...DEFAULT_VEHICLE });
export async function loadVehicle() {
  try {
    vehicle.set(normalizeVehicle(await invoke<unknown>('load_vehicle')));
  } catch {
    vehicle.set({ ...DEFAULT_VEHICLE });
  }
}
/** Speichert das Auto; wirft, wenn das Backend ablehnt (die Anzeige hat es schon). */
export async function saveVehicle(v: Vehicle) {
  vehicle.set(v);
  await invoke('save_vehicle', { vehicle: v });
}
