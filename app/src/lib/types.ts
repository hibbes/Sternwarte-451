export interface DtcStatus {
  test_failed: boolean; test_failed_this_cycle: boolean; pending: boolean; confirmed: boolean;
  test_not_completed_since_clear: boolean; test_failed_since_clear: boolean;
  test_not_completed_this_cycle: boolean; warning_indicator: boolean;
}
/** Zeitangaben eines Fehlers (Kilometer schon umgerechnet, 16 km je Schritt). */
export interface TimeInfo {
  first_km: number; last_km: number; count: number;
  cycles_since_last: number; cycles_saturated: boolean; lead_raw: number;
  /** RDKS: Sensor-ID und Rad bei U1162 bis U1165. */
  sensor_id: string | null; wheel: string | null;
  /** KWP: fehlerspezifische Bytes roh. UDS: weitere Datensätze roh. */
  extra_raw: string; more_raw: string;
}
/** Ergebnis der Zeitabfrage je Fehler. */
export type Times =
  | { kind: 'Stored'; value: TimeInfo } | { kind: 'NotStored' } | { kind: 'Missing' }
  | { kind: 'Unreadable'; value: string } | { kind: 'Rejected'; value: number };
export interface Fault {
  display: string; failure_type: number; status: DtcStatus;
  description: string | null; is_generic: boolean;
  is_kwp: boolean; status_raw: number;
  oem_hex: string | null; status_text: string | null;
  /** null = nicht abgefragt (nur „Fehler auslesen“). */
  times: Times | null;
  /** DTC-Rohbytes als Hex ("0D28FB", "D164"), für die Zeitabfrage. */
  dtc_hex: string;
}
export type EcuState =
  | { kind: 'Ok' } | { kind: 'Faults' } | { kind: 'Asleep' }
  | { kind: 'NoResponse' } | { kind: 'Nrc'; value: number } | { kind: 'Error'; value: string };
export interface EcuReport {
  name: string; icon: string; address: string; state: EcuState; faults: Fault[];
  hint: string | null; sensor_ids: string[];
  /** KWP-Modul: Zeitangaben nur über den experimentellen Mitschnitt, der vorübergehend
   *  aus ist (Knopf gesperrt). */
  is_kwp: boolean;
  /** Sicherheitsrelevant: Löschen nur einzeln und nach zweiter Rückfrage. */
  safety: boolean;
  /** Nur lesend (Airbag): kein Löschknopf, das Backend lehnt Löschen ab. */
  read_only: boolean;
  /** Rohantwort auf die Fehlerabfrage als Hex, null ohne Antwort. Geht beim Löschen mit
   *  der Karte zurück ans Backend (Befund). */
  raw: string | null;
  /** Nur Oberfläche: Hinweis aus der letzten Zeitabfrage dieser Karte. */
  times_note?: string | null;
}
/** Ergebnis von read_times: je angefragtem Code (gleiche Reihenfolge) ein Ergebnis. */
export interface TimesResult { times: Times[]; note: string | null; }
/** Ergebnis je Modul von clear_dtc und clear_all. `report` fehlt (null), wenn die Karte
 *  bleiben soll, wie sie ist (abgelehnt, nichts gelesen). `message` nennt keinen Pfad;
 *  `befund` ist der Pfad des Befunds, der in der Löschsitzung vor dem Löschen gespeichert
 *  wurde. */
export interface ClearResult {
  name: string; ok: boolean; message: string; report: EcuReport | null; befund: string | null;
}
/** Ergebnis von clear_all (eine Sitzung für alle Module): je Karte ein Ergebnis, oder
 *  `error`, wenn gar nichts gelöscht wurde (kein Stillstand, Befund nicht gespeichert). */
export interface ClearAllResult { results: ClearResult[]; error: string | null; }
/** RDKS-Zustand aus dem letzten 0x2FF-Frame (rdks::RdksState). */
export type RdksState =
  | 'Normal' | 'Fault' | 'FaultNoLamp' | 'PressureLoss' | 'Startup' | 'IgnitionOff'
  | 'IgnitionUnknown' | 'NoFrame' | 'Unavailable' | 'Unknown';
/** Herkunft des Drucks: aktueller Frame, letzter bekannter Wert (v.t.pressure), vom
 *  aktuellen Frame als ohne Signal gemeldet, oder gar nichts (kein aktueller Frame). */
export type TyreSource = 'Current' | 'LastKnown' | 'NoSignal' | 'NoValue';
export interface Wheel {
  label: string;
  /** Druck in kPa, null ohne Wert. */
  kpa: number | null;
  source: TyreSource;
  /** Das RDKS fordert für dieses Rad eine Warnlampe an. */
  warn: boolean;
}
export interface TyreReport {
  /** Das OVMS hat geantwortet; sonst ist `wheels` leer. */
  available: boolean;
  state: RdksState;
  /** Vorne links, vorne rechts, hinten links, hinten rechts. */
  wheels: Wheel[];
  /** Letzter 0x2FF-Frame als Hex ("06 c0 04 5a 57 59 59 fe"), null ohne Frame. */
  frame: string | null;
}
/** Zellwerte des Hochvoltakkus (cells::CellReport): Metriken, die das OVMS vom BMS vorhält.
 *  Spannungen in V, Temperaturen in °C, Kapazitäten in Ah; null heißt "kein Wert". */
export interface CellReport {
  /** false: keine Sitzung oder keine einzige Zellmetrik. */
  available: boolean;
  /** true: Auto wach (Zündung, Laden oder Hochvolt an), die Werte sind aktuell. false: das
   *  Auto schläft, die Werte sind der letzte bekannte Stand. null: nicht feststellbar. */
  live: boolean | null;
  /** Reihenfolge wie im OVMS, Zelle 1 zuerst. */
  cells: Cell[];
  temps: TempSensor[];
  pack: PackStats;
  /** Sekunden seit dem Start des OVMS (m.monotonic): längstmögliche Spanne für min, max,
   *  größte Abweichung und Warnstufe. */
  stats_since_secs: number | null;
}
export interface Cell {
  /** 1-basiert. */
  index: number;
  voltage: number | null;
  voltage_min: number | null;
  voltage_max: number | null;
  /** Größte Abweichung vom Packmittel in V, mit Vorzeichen. */
  dev_max: number | null;
  /** 0 ok, 1 Warnung, 2 Alarm (bleibt bis zum Zurücksetzen stehen). */
  alert: number;
  capacity_ah: number | null;
  capacity_min_ah: number | null;
}
export interface TempSensor {
  index: number; temp: number | null; min: number | null; max: number | null; alert: number;
}
export interface PackStats {
  /** Ladestand laut Anzeige und echter Ladestand des BMS, in %. */
  soc: number | null; real_soc: number | null;
  /** Gesundheit in %: Kapazität der schwächsten Zelle / 52 Ah (Schätzung des BMS). */
  soh: number | null;
  hv_voltage: number | null;
  voltage_avg: number | null; voltage_min: number | null; voltage_max: number | null;
  voltage_stddev: number | null; voltage_stddev_max: number | null;
  voltage_min_cell: number | null; voltage_max_cell: number | null;
  temp_avg: number | null; temp_min: number | null; temp_max: number | null;
  capacity_avg_ah: number | null;
  capacity_min_cell: number | null; capacity_max_cell: number | null;
  /** Güte der Kapazitätsschätzung, 0 bis 1. */
  capacity_quality: number | null;
  /** Tage seit der letzten Kapazitätsmessung des BMS. */
  last_meas_days: number | null;
}
/** Grund, warum die Sitzung zum OVMS scheiterte (status::ConnErrorKind), aus dem
 *  Fehlertext von ssh/sshpass eingeordnet. */
export type ConnErrorKind =
  | 'NameNotResolved' | 'Unreachable' | 'AuthFailed' | 'Timeout' | 'SshMissing' | 'Other';
export interface ConnError {
  kind: ConnErrorKind;
  /** Erste Fehlerzeile von ssh/sshpass (nie mit Passwort), etwa
   *  "ssh: Could not resolve hostname ovms.local: Name or service not known". */
  detail: string;
}
/** Fahrzeugstatus (status::StatusReport): eine SSH-Sitzung, nur Metriken, kein CAN-Senden.
 *  Liefert test_connection (Verbindungstest beim Start und im Einstellungsdialog) und
 *  vehicle_status (Knopf "Aktualisieren" im Dashboard). null heißt "kein Wert". */
export interface StatusReport {
  /** Die Sitzung lief und lieferte mindestens eine erwartete Zeile. */
  reachable: boolean;
  /** Nur bei reachable = false: der Grund, sofern einer bekannt ist. */
  error: ConnError | null;
  /** Ladestand laut Anzeige (v.b.soc) und echter Ladestand des BMS (xse.v.b.real.soc), in %. */
  soc: number | null;
  real_soc: number | null;
  /** Gesundheit in %, Schätzung des BMS aus der schwächsten Zelle (v.b.soh). */
  soh: number | null;
  /** Gesamtkilometer (v.p.odometer), immer in km. */
  odometer_km: number | null;
  /** true: Auto wach (Zündung an oder Laden), die Werte sind aktuell. false: das Auto
   *  schläft, die Werte sind der letzte Stand. null: nicht feststellbar. */
  live: boolean | null;
}

/** Ladeprotokoll (ladung.rs, charge.rs): Feldnamen wie im Backend (snake_case). */
export interface SeriesPoint { t: number; kw: number | null; soc: number | null }
/** Ein Zellvektor: Ladestand, Zellspannungen min, Mittel, max in mV. */
export interface CellPoint { t: number; soc: number | null; min: number; mean: number; max: number }
/** Ein Ladevorgang: Kennzahlen (flach) plus Zeitreihen und Lücken. Fehlen Zellwerte, ist
 *  `cells` leer und die Zellgrößen sind null. */
export interface SessionOut {
  /** Unix-Sekunden (UTC) des ersten Messpunkts. */
  start: number;
  minutes: number | null;
  soc_from: number | null; soc_to: number | null;
  real_soc_from: number | null; real_soc_to: number | null;
  kwh: number | null;
  kw_mean: number | null; kw_max: number | null;
  spread_start_mv: number | null; spread_50_mv: number | null; spread_end_mv: number | null;
  /** Bis zu fünf Zellen (Nummer 1-basiert, Abweichung vom Mittel in mV), tiefste zuerst. */
  weakest: [number, number][];
  temp_max: number | null;
  charger_plate_max: number | null;
  charger_socket_max: number | null;
  /** false: ohne E-Zeile, läuft noch oder wurde unterbrochen. */
  closed: boolean;
  files: string[];
  series: SeriesPoint[];
  cells: CellPoint[];
  /** Lücken (Ende des Vorgängers, Beginn), an denen Linien getrennt werden. */
  gaps: [number, number][];
}
export interface FetchedFile { name: string; text: string; final_copy: boolean }
/** Ergebnis einer Holen-Sitzung. `fetched[].text` trägt ganze Dateien: die Oberfläche
 *  zeigt nur Zahl und Namen. available false: die Sitzung kam nicht zustande, note sagt warum. */
export interface FetchReport {
  available: boolean;
  listed: number;
  removed: string[];
  fetched: FetchedFile[];
  failed: string[];
  /** Fertige lokale Kopien (abgeschlossen oder endgültig), die größer sind als gelistet: nicht aufgeräumt. */
  mismatch: string[];
  more: boolean;
  note: string | null;
}
/** Zellvektor eines Ladevorgangs nahe dem gesuchten Ladestand (Verlauf bei 80 %). */
export interface TrendPoint { start: number; soc: number; dev_mv: number[] }
export interface ChargeOut {
  fetch: FetchReport | null;
  /** Neueste zuerst. */
  sessions: SessionOut[];
  trend: TrendPoint[];
  problems: string[];
}
