import { invoke } from '@tauri-apps/api/core';
import type {
  EcuReport, TyreReport, CellReport, ChargeOut, ClearResult, ClearAllResult, TimesResult, StatusReport,
} from './types';
export const api = {
  readAll: (host: string, password: string) => invoke<EcuReport[]>('read_all', { host, password }),
  // Verbindungstest (Start, Einstellungsdialog): liest die Status-Sitzung, sendet nichts auf
  // den CAN-Bus. reachable sagt, ob das OVMS geantwortet hat, error nennt sonst den Grund.
  testConnection: (host: string, password: string) =>
    invoke<StatusReport>('test_connection', { host, password }),
  // Fahrzeugstatus fürs Dashboard (Knopf "Aktualisieren"): dieselbe Sitzung, nur Metriken.
  vehicleStatus: (host: string, password: string) =>
    invoke<StatusReport>('vehicle_status', { host, password }),
  tyrePressures: (host: string, password: string) => invoke<TyreReport>('tyre_pressures', { host, password }),
  // Zellwerte des Hochvoltakkus: eine Sitzung, nur Metriken lesen, kein CAN-Senden.
  cellValues: (host: string, password: string) => invoke<CellReport>('cell_values', { host, password }),
  // Ladeprotokoll: lokal gespeicherte Ladevorgänge, ohne OVMS.
  chargeSessions: () => invoke<ChargeOut>('charge_sessions'),
  // Neue Ladevorgänge vom OVMS holen und aufräumen: eine SSH-Sitzung.
  chargeFetch: (host: string, password: string) => invoke<ChargeOut>('charge_fetch', { host, password }),
  // confirmSafety: die zweite Rückfrage eines sicherheitsrelevanten Moduls ist bestätigt;
  // ohne sie lehnt das Backend dort ab. card: die Karte, wie sie angezeigt wird. Das
  // Backend liest den Fehlerspeicher in der Löschsitzung neu, löscht nur, was die Karte
  // zeigt, und speichert vorher einen Befund (ohne Befund kein Löschen).
  clearDtc: (host: string, password: string, name: string, confirmSafety: boolean, card: EcuReport) =>
    invoke<ClearResult>('clear_dtc', { host, password, name, confirmSafety, card }),
  // "Alle Fehler löschen": alle Karten in EINER SSH-Sitzung, sonst wie clearDtc.
  // Sicherheitsrelevante und Nur-Lese-Module lehnt das Backend hier selbst ab.
  clearAll: (host: string, password: string, cards: EcuReport[]) =>
    invoke<ClearAllResult>('clear_all', { host, password, cards }),
  // Zeitangaben zu den Codes (dtc_hex) eines Moduls, EINE SSH-Sitzung. Nie experimentell:
  // Der KWP-Mitschnitt ist vorübergehend aus (S7), das Backend lehnt ihn ohnehin ab.
  readTimes: (host: string, password: string, name: string, dtcs: string[]) =>
    invoke<TimesResult>('read_times', { host, password, name, dtcs, experimental: false }),
  // Starthinweis: bestätigte Version (0: nie), Version merken, App beenden.
  loadNotice: () => invoke<number>('load_notice'),
  saveNotice: (version: number) => invoke<void>('save_notice', { version }),
  quitApp: () => invoke<void>('quit_app'),
};
