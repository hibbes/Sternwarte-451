// @ts-nocheck: Browser-Skript der Testattrappe, nicht Teil der App (svelte-check prueft
// tests/**/*.js mit, die strengen App-Typen gelten hier nicht).
// Tauri-Attrappe fuer den Oberflaechentest (ui-smoke.test.mjs). Wird vor der App geladen,
// spielt das Szenario aus ?s=<name> ab und schreibt Momentaufnahmen in <pre id="probe">.
// Kein OVMS, kein Netz: jede Tauri-Anfrage beantwortet diese Datei selbst.
(function () {
  const s = new URLSearchParams(location.search).get('s');
  const calls = [];
  // Je clear_dtc: Modul, confirmSafety und Rohantwort der Karte; je Karte von clear_all:
  // Modul, "alle" und Rohantwort.
  const clears = [];
  // Je save_vehicle: das gespeicherte Auto als JSON.
  const vehicleSaves = [];
  const snaps = [];
  const later = (ms, fn) => new Promise((res, rej) => setTimeout(() => {
    try { res(fn()); } catch (e) { rej(e); }
  }, ms));
  const fault = {
    display: 'B1088', failure_type: 0, status: {}, description: 'Testtext', is_generic: false,
    is_kwp: true, status_raw: 0x20, oem_hex: '9088', status_text: 'gespeichert', times: null,
    dtc_hex: '9088',
  };
  const report = (name, extra = {}) => ({
    name, icon: 'climate', address: '0x7A2 / 0x7A3', state: { kind: 'Faults' },
    faults: [fault], hint: null, sensor_ids: [], is_kwp: true, safety: false, read_only: false,
    raw: '01 90 88 20', ...extra,
  });
  const noTyres = { available: false, state: 'NoFrame', wheels: [], frame: null };
  // Zellwerte wie cells::CellReport. Die Zahlen stammen aus der echten Sitzung
  // app/core/testdata/ovms_cells_awake_session.txt (23.10.2026, Zuendung an); Kapazitaeten
  // hier im Rohwert des OVMS (As/10), das Backend liefert sie in Ah (Rohwert / 360).
  const AWAKE = {
    v: [
      4.135,4.114,4.133,4.134,4.132,4.134,4.132,4.135,4.132,4.133,4.133,4.135,4.131,4.133,4.132,
      4.133,4.133,4.135,4.132,4.133,4.132,4.133,4.134,4.135,4.134,4.135,4.13,4.114,4.133,4.135,
      4.135,4.129,4.133,4.135,4.133,4.133,4.133,4.133,4.131,4.134,4.132,4.13,4.133,4.134,4.132,
      4.132,4.132,4.133,4.133,4.134,4.132,4.128,4.133,4.129,4.132,4.131,4.132,4.13,4.127,4.132,
      4.134,4.108,4.11,4.126,4.128,4.11,4.131,4.133,4.131,4.132,4.13,4.125,4.116,4.13,4.124,4.131,
      4.131,4.13,4.128,4.133,4.13,4.132,4.131,4.132,4.123,4.123,4.132,4.134,4.133,4.133,4.128,
      4.136,4.112],
    vmin: [
      3.455,3.44,3.455,3.453,3.453,3.453,3.454,3.456,3.456,3.455,3.456,3.456,3.455,3.459,3.458,
      3.461,3.46,3.46,3.459,3.457,3.457,3.459,3.461,3.458,3.457,3.456,3.454,3.442,3.456,3.458,
      3.449,3.431,3.449,3.449,3.448,3.449,3.444,3.45,3.45,3.447,3.449,3.45,3.453,3.45,3.451,3.451,
      3.45,3.454,3.455,3.452,3.451,3.43,3.444,3.434,3.446,3.441,3.443,3.438,3.432,3.447,3.44,3.405,
      3.404,3.428,3.435,3.417,3.435,3.436,3.438,3.44,3.441,3.433,3.426,3.448,3.429,3.45,3.447,
      3.438,3.444,3.449,3.442,3.455,3.454,3.454,3.424,3.428,3.441,3.454,3.454,3.454,3.432,3.436,
      3.41],
    vmax: [
      4.193,4.174,4.191,4.191,4.193,4.192,4.191,4.192,4.191,4.191,4.192,4.192,4.191,4.19,4.191,
      4.189,4.191,4.192,4.191,4.19,4.191,4.191,4.192,4.192,4.192,4.191,4.19,4.171,4.191,4.191,
      4.193,4.196,4.194,4.195,4.193,4.193,4.194,4.193,4.192,4.194,4.193,4.19,4.193,4.195,4.193,
      4.192,4.193,4.193,4.192,4.193,4.192,4.193,4.195,4.196,4.193,4.193,4.192,4.194,4.195,4.19,
      4.194,4.181,4.183,4.193,4.194,4.18,4.196,4.196,4.194,4.195,4.193,4.191,4.186,4.191,4.193,
      4.19,4.192,4.193,4.191,4.191,4.192,4.188,4.19,4.187,4.194,4.191,4.193,4.187,4.19,4.189,4.193,
      4.194,4.182],
    dev: [
      0.0132,-0.02399,0.00732,0.00742,0.00941,0.00842,0.00641,0.00652,0.00841,0.00666,0.00984,
      0.00767,0.00744,0.00764,0.00886,0.01078,0.01118,0.00825,0.00911,0.00781,0.00957,0.01018,
      0.01141,0.00665,0.01141,0.00742,0.00809,-0.02434,0.00808,0.01132,0.01432,-0.01343,0.00748,
      0.00787,0.00787,0.00787,0.00687,0.00648,0.00641,0.00601,0.00987,0.01087,0.00865,0.00717,
      0.00841,0.00925,0.01087,0.00759,0.00582,0.00687,0.00887,-0.01252,0.00801,-0.00913,0.00697,
      -0.00559,0.00787,-0.00713,-0.01213,0.00681,0.00845,-0.03343,-0.04313,-0.01543,0.00796,
      -0.02643,0.00788,-0.00872,-0.00713,0.00631,0.00446,-0.00895,-0.01952,0.00548,-0.01613,
      0.00581,0.00841,-0.00672,0.00701,0.00748,0.00541,0.01287,0.01487,0.01001,-0.01713,-0.01513,
      0.00801,0.01287,0.01601,0.01301,-0.00713,0.01068,-0.02719],
    alert: [
      0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
      0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
      0],
    cap: [
      18136,18094,18179,18179,18179,18179,18053,18011,18011,18053,17970,18053,18011,18094,18011,
      18053,18179,18053,18011,18053,18094,18221,18221,18053,18136,18094,18011,17928,17970,18053,
      18011,18136,18136,18053,18136,18011,18053,17928,18011,17970,17970,17847,17887,17928,17928,
      17928,17847,17970,17928,17970,17928,18094,18094,18011,18053,18011,18094,18053,18011,17928,
      17970,17847,17806,18094,18053,17928,17970,17970,18011,18011,18011,18011,17887,17928,17847,
      17928,17928,17928,17928,17970,17928,17847,17887,17847,17928,17887,17970,17887,17928,17928,
      18011,17928,17928],
    capMin: [
      16815,16761,16924,16896,16869,16869,16924,16924,16896,16924,16924,16924,16842,16924,16951,
      16896,16951,16924,16951,16924,16896,16978,17034,16924,16978,16951,16951,16869,16896,16924,
      16788,16523,16869,16896,16815,16869,16815,16815,16896,16815,16815,16842,16869,16815,16869,
      16815,16842,16951,16951,16951,16951,16681,16842,16708,16842,16788,16869,16734,16681,16896,
      16655,16317,16179,16523,16681,16523,16628,16655,16681,16655,16681,16655,16575,16842,16575,
      16815,16815,16628,16869,16842,16761,16842,16842,16951,16655,16602,16788,16896,16951,16869,
      16628,16628,16471],
    t: [14.9688,15.7969,15.4375,15.4375,16.2344,15.6094,15.5156,16.3906,15.625],
    tmin: [9.40625,9.57812,9.71875,9.78125,9.98438,9.875,9.82812,9.85938,9.71875],
    tmax: [27.4688,29.2969,28.3438,27.25,27.3438,27.4375,28.5781,28.7344,29.7969],
    talert: [0,0,0,0,0,0,0,0,0],
  };
  // Bus schlief (app/core/testdata/ovms_cells_asleep_session.txt, 23.10.2026 19:31): Tiefst-
  // und Hoechstwerte, Abweichung, Warnstufe und kleinste Kapazitaet wie wach (dieselbe
  // Statistik seit dem Neustart); Spannung, Kapazitaet (aeltere Messung) und Temperatur eigen.
  const ASLEEP = {
    ...AWAKE,
    v: [
      4.169,4.149,4.168,4.168,4.167,4.169,4.167,4.169,4.166,4.168,4.167,4.169,4.166,4.167,4.166,4.167,
      4.167,4.17,4.166,4.167,4.166,4.168,4.168,4.17,4.168,4.169,4.165,4.149,4.167,4.169,4.17,4.165,
      4.168,4.169,4.167,4.167,4.167,4.167,4.165,4.168,4.166,4.164,4.167,4.168,4.166,4.166,4.166,4.166,
      4.166,4.166,4.164,4.162,4.167,4.164,4.166,4.165,4.165,4.166,4.162,4.165,4.169,4.146,4.148,4.162,
      4.162,4.146,4.166,4.168,4.165,4.167,4.165,4.16,4.152,4.164,4.159,4.165,4.165,4.164,4.161,4.166,
      4.164,4.165,4.164,4.165,4.158,4.159,4.166,4.167,4.165,4.165,4.162,4.17,4.148],
    cap: [
      16815,16761,16924,16896,16869,16869,16924,16924,16896,16924,16924,16924,16842,16924,16951,
      16896,16951,16924,16951,16924,16896,16978,17034,16924,16978,16951,16951,16869,16896,16924,
      16788,16523,16869,16896,16815,16869,16815,16815,16896,16815,16815,16842,16869,16815,16869,
      16815,16842,16951,16951,16951,16951,16681,16842,16708,16842,16788,16869,16734,16681,16896,
      16655,16317,16191,16523,16681,16523,16628,16655,16681,16655,16681,16655,16575,16842,16575,
      16815,16815,16628,16869,16842,16761,16842,16842,16951,16655,16602,16788,16896,16951,16869,
      16628,16628,16471],
    t: [15.2344,15.875,15.6875,15.6719,16.3594,15.9062,15.7969,16.5469,16.0469],
  };
  const ah = x => x / 360;
  // Zellen und Fuehler einer Sitzung wie cells::CellReport.
  const cellsOf = L => ({
    cells: L.v.map((v, i) => ({
      index: i + 1, voltage: v, voltage_min: L.vmin[i], voltage_max: L.vmax[i],
      dev_max: L.dev[i], alert: L.alert[i], capacity_ah: ah(L.cap[i]),
      capacity_min_ah: ah(L.capMin[i]),
    })),
    temps: L.t.map((t, i) => ({
      index: i + 1, temp: t, min: L.tmin[i], max: L.tmax[i], alert: L.talert[i],
    })),
  });
  const cellReport = {
    available: true, live: true,
    ...cellsOf(AWAKE),
    pack: {
      soc: 98.5, real_soc: 97.1, soh: 95.1175, hv_voltage: 386.8,
      voltage_avg: 4.13031, voltage_min: 4.108, voltage_max: 4.136,
      voltage_stddev: 0.00583, voltage_stddev_max: 0.0100995,
      voltage_min_cell: 62, voltage_max_cell: 92,
      temp_avg: 15.67, temp_min: 14.9688, temp_max: 16.3906,
      capacity_avg_ah: ah(18002.1), capacity_min_cell: 63, capacity_max_cell: 22,
      capacity_quality: 0.750729, last_meas_days: 0,
    },
    stats_since_secs: 2349908,
  };
  const asleepReport = {
    available: true, live: false,
    ...cellsOf(ASLEEP),
    pack: {
      soc: 100, real_soc: 97.8, soh: 86.4904, hv_voltage: 4.5,
      voltage_avg: 4.16461, voltage_min: 4.146, voltage_max: 4.17,
      voltage_stddev: 0.00527, voltage_stddev_max: 0.0100995,
      voltage_min_cell: 62, voltage_max_cell: 18,
      temp_avg: 15.9, temp_min: 15.2344, temp_max: 16.5469,
      capacity_avg_ah: ah(16805.6), capacity_min_cell: 63, capacity_max_cell: 23,
      capacity_quality: 0.67248, last_meas_days: 6,
    },
    stats_since_secs: 2349221,
  };
  // Luecken (erfunden auf Basis der wachen Sitzung): Zellen 5 bis 7 ohne Spannung, keine
  // Kapazitaeten, kein SOH, keine tiefste Temperatur, Frische unbekannt; Zelle 30 mit Alarm,
  // Fuehler 4 mit Warnung.
  const gapsReport = {
    ...cellReport, live: null,
    cells: cellReport.cells.map(c => ({
      ...c, voltage: c.index >= 5 && c.index <= 7 ? null : c.voltage,
      capacity_ah: null, capacity_min_ah: null, alert: c.index === 30 ? 2 : c.alert,
    })),
    temps: cellReport.temps.map(t => (t.index === 4 ? { ...t, alert: 1 } : t)),
    pack: { ...cellReport.pack, soh: null, temp_min: null, capacity_avg_ah: null,
      capacity_min_cell: null, capacity_max_cell: null },
  };
  // Keine Antwort (cells::CellReport::unavailable).
  const noCells = {
    available: false, live: null, cells: [], temps: [],
    pack: Object.fromEntries(Object.keys(cellReport.pack).map(k => [k, null])), stats_since_secs: null,
  };
  // Antwort ohne Zellwerte: Neustart des OVMS bei schlafendem Auto, alle Metriken ohne Wert
  // (ovms.rs, Test cells_empty_metrics_after_restart).
  const emptyCells = { ...noCells, available: true, live: false, stats_since_secs: 42 };
  // Fahrzeugstatus wie status::StatusReport. Schlafend aus der echten Sitzung
  // app/core/testdata/ovms_status_asleep_session.txt (23.10.2026, Kilometerstand dort durch
  // 12345 ersetzt); wach mit dem Ladestand der wachen Akku-Sitzung.
  const statusAsleep = {
    reachable: true, error: null, soc: 100, real_soc: 98.3, soh: 95.1175, odometer_km: 12345, live: false,
  };
  const statusAwake = { ...statusAsleep, soc: 98.5, real_soc: 97.1, odometer_km: 12346, live: true };
  // Sitzung gescheitert, Grund aus dem Fehlertext von ssh (status::ConnError).
  const unreachable = (kind, detail) => ({
    reachable: false, error: { kind, detail }, soc: null, real_soc: null, soh: null, odometer_km: null, live: null,
  });
  // Zeilen von ssh wie am 23.10.2026, mit dem Host der Attrappe.
  const NO_ROUTE = 'ssh: connect to host h port 22: No route to host';
  const NO_NAME = 'ssh: Could not resolve hostname h: Name or service not known';
  const REFUSED = 'ssh: connect to host h port 22: Connection refused';
  // "Fehler auslesen", Sitzung gescheitert: jede Karte traegt die Zeile von ssh
  // (ovms::session_failure).
  const errorCards = line => ['Klimaregelung', 'Schalthebel', 'ESP / ABS'].map(n =>
    report(n, { state: { kind: 'Error', value: line }, faults: [], raw: null }));
  // Antwort je geloeschtem Modul wie commands::ClearOut: Meldung ohne Pfad, Befund extra.
  const cleared = name => ({
    name, ok: true, message: `${name} gelöscht.`, report: { ...report(name), state: { kind: 'Ok' }, faults: [] },
    befund: `/daten/befunde/2026-09-26_08-39-14_${name}.json`,
  });
  const fine = {
    // Starthinweis schon bestaetigt (jede Version): die anderen Szenarien sehen ihn nicht.
    load_notice: () => later(5, () => 999),
    save_notice: () => later(20, () => null),
    quit_app: () => later(5, () => null),
    load_config: () => later(10, () => ({ host: 'h', password: 'p' })),
    // Das eigene Auto (vehicle.json): Mareks smart, wie die Voreinstellung.
    load_vehicle: () => later(5, () => ({ tridion: '#b9bec5', body: '#16171a', cabrio: true })),
    save_vehicle: () => later(10, () => null),
    // Verbindungstest und Fahrzeugstatus: dieselbe Status-Sitzung (nur Metriken).
    test_connection: () => later(50, () => statusAsleep),
    vehicle_status: () => later(100, () => statusAwake),
    read_all: () => later(100, () => [report('Klimaregelung'), report('Schalthebel')]),
    tyre_pressures: () => later(200, () => noTyres),
    cell_values: () => later(300, () => cellReport),
    charge_sessions: () => later(5, () => emptyCharge),
    charge_fetch: () => later(300, () => emptyCharge),
    read_times: a => later(100, () => ({ times: a.dtcs.map(() => ({ kind: 'NotStored' })), note: null })),
    clear_dtc: a => later(200, () => cleared(a.name)),
    // Alle Karten in EINER Sitzung, Antwortform wie commands::ClearAllOut.
    clear_all: a => later(300, () => ({ results: a.cards.map(c => cleared(c.name)), error: null })),
  };
  // Ladevorgaenge wie ladung::ChargeOut, alle Werte erfunden: Ladevorgang A mit Zellwerten und
  // einer Luecke, Ladevorgang B ohne Zellwerte (BMS hat nicht geantwortet) und ohne E-Zeile.
  const emptyCharge = { fetch: null, sessions: [], trend: [], problems: [] };
  const chargeSession = (o = {}) => ({
    start: 1796474400, minutes: 85, soc_from: 41, soc_to: 80, real_soc_from: 40.2, real_soc_to: 79.1,
    kwh: 12.34, kw_mean: 6.2, kw_max: 7.1, spread_start_mv: 12, spread_50_mv: 9, spread_end_mv: 18,
    weakest: [[63, -43], [62, -30], [75, -22], [42, -10], [47, -8]],
    temp_max: 24.5, charger_plate_max: 40, charger_socket_max: null, closed: true,
    files: ['20261205-1240.csv'],
    series: Array.from({ length: 18 }, (_, i) => ({ t: 1796474400 + i * 300, kw: 7.1 - (i > 14 ? (i - 14) * 1.5 : 0), soc: 41 + i * 2.3 })).filter((_, i) => i !== 7),
    cells: Array.from({ length: 18 }, (_, i) => ({ t: 1796474400 + i * 300, soc: 41 + i * 2.3, min: 3700 + i * 14, mean: 3715 + i * 14, max: 3728 + i * 14 + (i > 12 ? i : 0) })).filter((_, i) => i !== 7),
    gaps: [[1796474400 + 6 * 300, 1796474400 + 8 * 300]],
    ...o,
  });
  const chargeSessionB = chargeSession({
    start: 1796380800, minutes: 31, soc_from: 55, soc_to: 68, kwh: 3.9, kw_mean: 7.4, kw_max: 7.5,
    spread_start_mv: null, spread_50_mv: null, spread_end_mv: null, weakest: [], temp_max: null,
    charger_plate_max: null, charger_socket_max: null, closed: false, files: ['20261204-1040.csv'],
    series: Array.from({ length: 6 }, (_, i) => ({ t: 1796380800 + i * 360, kw: 7.4, soc: 55 + i * 2.6 })),
    cells: [], gaps: [],
  });
  const chargeShown = {
    fetch: { available: true, listed: 3, removed: ['20261203-0900.csv', '20261203-1800.csv'],
      fetched: [{ name: '20261205-1240.csv', text: '', final_copy: true }, { name: '20261204-1040.csv', text: '', final_copy: false }, { name: '20261203-0900.csv', text: '', final_copy: true }],
      failed: [], mismatch: [], more: false, note: null },
    sessions: [chargeSession(), chargeSessionB],
    trend: [{ start: 1796088000, soc: 80, dev_mv: [0, -4, -9, 2, -20, 1] }, { start: 1796474400, soc: 80, dev_mv: [1, -6, -12, 2, -30, 0] }],
    problems: ['20261203-0900.csv: Zeile 12 verworfen (falsche Feldanzahl)'],
  };
  const fail = ms => () => later(ms, () => { throw 'SSH weg'; });
  const scenarios = {
    // Start mit Status: Dashboard unter Sprechblase, dann "Aktualisieren" (Ladeanzeige).
    dashStart: { h: {}, steps: [[400, 'snap'], [500, 'Aktualisieren'], [550, 'snap'], [1000, 'snap']] },
    // Host nicht aufloesbar (Vorfall 23.10.2026): Leiste nennt den Grund, der Dialog auch.
    startNameNotResolved: {
      h: {
        load_config: () => later(10, () => ({ host: 'ovms.local', password: 'p' })),
        test_connection: () => later(50, () => unreachable('NameNotResolved',
          'ssh: Could not resolve hostname ovms.local: Name or service not known')),
      },
      steps: [[400, 'snap'], [500, 'Einstellungen'], [600, 'Verbinden'], [900, 'snap']],
    },
    // Noch nie verbunden: kein Dashboard, Auslesen oeffnet die Einstellungen mit leerem Host.
    noConfig: {
      h: { load_config: () => later(10, () => null) },
      steps: [[400, 'snap'], [500, 'Fehler auslesen'], [600, 'snap'], [700, 'Verbinden'], [900, 'snap']],
    },
    // Jede Sitzung scheitert: alle Karten Error, mit derselben Zeile von ssh wie beim
    // Verbindungstest (dieselbe Ursache, der Grund bleibt in der Leiste).
    readAllErrors: {
      h: {
        test_connection: () => later(50, () => unreachable('Unreachable', NO_ROUTE)),
        read_all: () => later(100, () => errorCards(NO_ROUTE)),
      },
      steps: [[400, 'snap'], [500, 'Fehler auslesen'], [1000, 'snap']],
    },
    // Erst verbunden (Verbindungstest beim Start), dann scheitert "Fehler auslesen" ganz, etwa
    // nach einem Netzwechsel: Die jüngste Sitzung entscheidet, die Leiste sagt nicht mehr
    // "verbunden", und das Dashboard zeigt seine Werte als älteren Stand.
    okThenErrors: {
      h: { read_all: () => later(100, () => errorCards(NO_NAME)) },
      steps: [[400, 'snap'], [500, 'Fehler auslesen'], [900, 'snap']],
    },
    // Karten mit Antwort, dann scheitert "Aktualisieren" (abgewiesen): Leiste mit Grund trotz
    // alter Karten, Dashboard mit Zeile, warum kein Wert. Reifendruck ohne Antwort aendert
    // daran nichts, HV-Akku mit Antwort belegt die Verbindung wieder.
    refreshFails: {
      h: { vehicle_status: () => later(100, () => unreachable('Unreachable', REFUSED)) },
      steps: [[500, 'Fehler auslesen'], [900, 'snap'], [1000, 'Aktualisieren'], [1400, 'snap'],
        [1500, 'Reifendruck'], [1900, 'snap'], [2000, 'HV-Akku'], [2500, 'snap']],
    },
    // Hinweis auf den Loeschweg bei CAN-Write aus, "Alle Fehler löschen" im Dashboard bei an.
    clearHints: {
      h: {
        read_all: () => later(100, () => [report('Klimaregelung'), report('ESP / ABS', { safety: true }),
          report('Airbag / Rückhaltesysteme (sehr wahrscheinlich)', { read_only: true })]),
      },
      steps: [[500, 'Fehler auslesen'], [900, 'snap'], [1000, 'cw'], [1100, 'Einschalten'], [1200, 'snap'],
        [1300, 'Alle Fehler löschen'], [1400, 'snap']],
    },
    readAllFail: { h: { read_all: fail(300) }, steps: [[500, 'Fehler auslesen'], [7000, 'snap']] },
    clearAllFail: {
      h: { clear_all: fail(200) },
      steps: [[500, 'Fehler auslesen'], [1000, 'cw'], [1100, 'Einschalten'], [1200, 'Alle Fehler löschen'], [1400, 'Ja, alle'], [6000, 'snap']],
    },
    tyresFail: { h: { tyre_pressures: fail(200) }, steps: [[500, 'Reifendruck'], [3000, 'snap']] },
    tyresShown: { h: {}, steps: [[500, 'Reifendruck'], [1500, 'snap']] },
    // HV-Akku nach dem Reifendruck: Ladeanzeige waehrend der Abfrage, Karte unter der
    // Reifendruck-Karte, Tooltip der Zelle 63 unter dem Zeiger und wieder weg, Umschalten auf
    // Kapazitaet, dann der Zellwaehler per Tastatur auf Zelle 62.
    cellsShown: {
      h: {},
      steps: [[600, 'Reifendruck'], [1000, 'HV-Akku'], [1100, 'snap'], [1600, 'snap'],
        [1700, 'cellhover:63'], [1800, 'snap'], [1900, 'cellleave'], [2000, 'snap'],
        [2100, 'mode:Kapazität'], [2200, 'snap'], [2300, 'cellpick:62'], [2400, 'snap']],
    },
    // Ladevorgaenge holen: Ladeanzeige, Liste mit zwei Vorgaengen, Einzelansicht mit Zellwerten,
    // zurueck, Einzelansicht ohne Zellwerte (Hinweis statt Zelldiagramme).
    chargeShown: {
      h: { charge_fetch: () => later(300, () => chargeShown) },
      steps: [[400, 'snap'], [500, 'Ladevorgänge'], [600, 'snap'], [1200, 'snap'], [1300, 'row:0'],
        [1400, 'snap'], [1500, 'Zurück zur Liste'], [1600, 'row:1'], [1700, 'snap']],
    },
    // Liste, dann Einzelansicht des ersten Vorgangs stehen lassen (fuer Bildschirmfotos).
    chargeDetail: {
      h: { charge_fetch: () => later(100, () => chargeShown) },
      steps: [[500, 'Ladevorgänge'], [1000, 'row:0']],
    },
    chargeList: {
      h: { charge_fetch: () => later(100, () => chargeShown) },
      steps: [[500, 'Ladevorgänge']],
    },
    // Keine Antwort vom OVMS beim Holen: nie eine Erfolgsmeldung.
    chargeNoAnswer: {
      h: { charge_fetch: () => later(100, () => ({ ...emptyCharge, fetch: { available: false, listed: 0, removed: [], fetched: [], failed: [], mismatch: [], more: false, note: 'Keine Antwort vom OVMS.' } })) },
      steps: [[500, 'Ladevorgänge'], [1200, 'snap']],
    },
    cellsFail: { h: { cell_values: fail(200) }, steps: [[500, 'HV-Akku'], [3000, 'snap']] },
    // Letzter Stand bei schlafendem Auto (echte Sitzung), Tooltip der Zelle 93.
    cellsAsleep: {
      h: { cell_values: () => later(100, () => asleepReport) },
      steps: [[500, 'HV-Akku'], [1200, 'snap'], [1300, 'cellhover:93'], [1400, 'snap']],
    },
    // Fehlende Werte: Kacheln "kein Wert", Kapazitaet gesperrt, Luecken im Diagramm, dann der
    // Versuch, auf Kapazitaet umzuschalten.
    cellsGaps: {
      h: { cell_values: () => later(100, () => gapsReport) },
      steps: [[500, 'HV-Akku'], [1200, 'snap'], [1300, 'mode:Kapazität'], [1400, 'snap']],
    },
    cellsEmpty: {
      h: { cell_values: () => later(100, () => emptyCells) },
      steps: [[500, 'HV-Akku'], [1500, 'snap']],
    },
    // Keine Antwort: Pille und Fusszeile, sonst nichts.
    cellsNoAnswer: {
      h: { cell_values: () => later(100, () => noCells) },
      steps: [[500, 'HV-Akku'], [1500, 'snap']],
    },
    clearAllSkipsSafety: {
      h: {
        read_all: () => later(100, () => [report('Klimaregelung'), report('ESP / ABS', { safety: true }),
          report('Airbag / Rückhaltesysteme (sehr wahrscheinlich)', { read_only: true })]),
      },
      steps: [[500, 'Fehler auslesen'], [1000, 'cw'], [1100, 'Einschalten'], [1200, 'Alle Fehler löschen'], [1400, 'Ja, alle'], [3000, 'snap']],
    },
    // Zwei loeschbare Module: ein Aufruf, eine Sitzung.
    clearAllTwo: {
      h: {},
      steps: [[500, 'Fehler auslesen'], [1000, 'cw'], [1100, 'Einschalten'], [1200, 'Alle Fehler löschen'], [1800, 'Ja, alle'], [3000, 'snap']],
    },
    // Kein Stillstand: das Backend loescht nichts und nennt keinen Befund.
    clearAllMoving: {
      h: {
        read_all: () => later(100, () => [report('Klimaregelung'), report('ESP / ABS', { safety: true })]),
        clear_all: () => later(200, () => ({
          results: [], error: 'Nur am stehenden Fahrzeug: Das OVMS meldet 12km/h. Nichts gelöscht.',
        })),
      },
      steps: [[500, 'Fehler auslesen'], [1000, 'cw'], [1100, 'Einschalten'], [1200, 'Alle Fehler löschen'], [1800, 'Ja, alle'], [3000, 'snap']],
    },
    clearOneFail: {
      h: { clear_dtc: fail(200) },
      steps: [[500, 'Fehler auslesen'], [1000, 'cw'], [1100, 'Einschalten'], [1200, 'Fehler löschen'], [1400, 'Ja, löschen'], [4000, 'snap']],
    },
    dialogs: {
      h: { read_all: () => later(100, () => [report('Klimaregelung'), report('ESP / ABS', { safety: true })]) },
      steps: [[300, 'snap'], [500, 'Fehler auslesen'], [1000, 'cw'], [1100, 'snap'], [1200, 'Einschalten'],
        [1300, 'snap'], [1400, 'clear:ESP / ABS'], [1500, 'snap'], [1600, 'Ja, löschen'], [1700, 'snap'],
        [1800, 'Ja, trotzdem löschen'], [2300, 'snap'], [2400, 'clear:Klimaregelung'], [2500, 'key:Escape'],
        [2600, 'snap'], [2700, 'cw'], [2800, 'snap']],
    },
    confirmWhileBusy: {
      h: { tyre_pressures: () => later(10000, () => noTyres) },
      steps: [[500, 'Fehler auslesen'], [1000, 'cw'], [1100, 'Einschalten'], [1200, 'Fehler löschen'], [1400, 'Reifendruck'],
        [1600, 'snap'], [1700, 'Ja, löschen'], [2500, 'snap']],
    },
    // Erster Start: Hinweis vor jeder Verbindung, Escape schliesst ihn nicht.
    noticeFirst: {
      h: { load_notice: () => later(5, () => 0) },
      steps: [[300, 'snap'], [400, 'key:Escape'], [500, 'snap'], [600, 'Verstanden'], [1200, 'snap']],
    },
    noticeQuit: {
      h: { load_notice: () => later(5, () => 0) },
      steps: [[300, 'Beenden'], [800, 'snap']],
    },
    // Hinweisversion nicht lesbar: lieber einmal zu oft zeigen.
    noticeLoadFails: {
      h: { load_notice: fail(5) },
      steps: [[300, 'snap']],
    },
    // KWP-Zeitangaben aus (S7): Knopf gesperrt mit Erklaerung, UDS liest weiter.
    kwpTimesOff: {
      h: {
        read_all: () => later(100, () => [report('Klimaregelung'),
          report('Ladegerät (NLG6)', { is_kwp: false, icon: 'plug', address: '0x61A / 0x483' })]),
      },
      steps: [[500, 'Fehler auslesen'], [1000, 'card:Klimaregelung:Zeitangaben lesen'], [1100, 'snap'],
        [1200, 'card:Ladegerät (NLG6):Zeitangaben lesen'], [1800, 'snap']],
    },
    // Doppelklick auf "Ja, löschen" eines Sicherheitsmoduls: Der erste Klick oeffnet Stufe 2
    // an derselben Stelle, der zweite (Klickzahl 2) trifft, was dort jetzt liegt.
    dblPoint: {
      h: { read_all: () => later(100, () => [report('ESP / ABS', { safety: true })]) },
      steps: [[500, 'Fehler auslesen'], [1000, 'cw'], [1100, 'Einschalten'], [1300, 'clear:ESP / ABS'],
        [1900, 'dblpoint:Ja, löschen'], [2400, 'snap']],
    },
    // Dieselben Klicks direkt auf "Ja, trotzdem löschen": Klickzahl 2, dann ein einfacher
    // Klick kurz nach dem Oeffnen. Beide zaehlen nicht; ein spaeterer Klick loescht.
    dblDirect: {
      h: { read_all: () => later(100, () => [report('ESP / ABS', { safety: true })]) },
      steps: [[500, 'Fehler auslesen'], [1000, 'cw'], [1100, 'Einschalten'], [1300, 'clear:ESP / ABS'],
        [1900, 'press1:Ja, löschen'], [2020, 'press2:Ja, trotzdem löschen'],
        [2150, 'press1:Ja, trotzdem löschen'], [2300, 'snap'], [2900, 'press1:Ja, trotzdem löschen'],
        [3500, 'snap']],
    },
    whileReading: {
      h: { read_all: () => later(5000, () => []) },
      steps: [[500, 'snap'], [600, 'Fehler auslesen'], [1000, 'snap']],
    },
    // Gespeichert ist ein rotes Coupe mit schwarzem Tridion: Die Ladeanzeige faehrt es.
    vehicleShown: {
      h: {
        load_vehicle: () => later(5, () => ({ tridion: '#2B2B2E', body: '#c8102e', cabrio: false })),
        read_all: () => later(5000, () => []),
      },
      steps: [[600, 'Fehler auslesen'], [1000, 'snap']],
    },
    // Auto nicht lesbar: Mareks smart (Voreinstellung).
    vehicleLoadFails: {
      h: { load_vehicle: fail(5), read_all: () => later(5000, () => []) },
      steps: [[600, 'Fehler auslesen'], [1000, 'snap']],
    },
    // Farben im Einstellungsdialog waehlen: Vorschau folgt, jede Wahl wird gespeichert, keine
    // SSH-Sitzung dafuer. Zuletzt eine freie Farbe und Schliessen.
    vehicleSettings: {
      h: {},
      steps: [[500, 'Einstellungen'], [700, 'snap'], [800, 'pick:Karosserie:Rot'], [900, 'pick:Dach:Coupé'],
        [1000, 'pick:Tridion:Schwarz'], [1100, 'snap'], [1200, 'pick:Karosserie:frei'],
        [1300, 'hex:Karosserie:#123456'], [1400, 'snap'], [1500, 'Schließen'], [1600, 'snap']],
    },
    vehicleSaveFails: {
      h: { save_vehicle: fail(10) },
      steps: [[500, 'Einstellungen'], [700, 'pick:Karosserie:Rot'], [900, 'snap']],
    },
  };
  const scen = scenarios[s] || { h: {}, steps: [] };
  const handlers = { ...fine, ...scen.h };
  window.__TAURI_INTERNALS__ = {
    invoke: (cmd, args) => {
      calls.push(cmd);
      if (cmd === 'clear_dtc') clears.push(`${args.name}:${args.confirmSafety}:${args.card?.raw}`);
      if (cmd === 'clear_all') for (const c of args.cards) clears.push(`${c.name}:alle:${c.raw}`);
      if (cmd === 'save_notice') calls.push(`notice_version=${args.version}`);
      if (cmd === 'read_times') calls.push(`read_times:${args.name}:${args.experimental}`);
      if (cmd === 'save_vehicle') vehicleSaves.push(JSON.stringify(args.vehicle));
      const f = handlers[cmd];
      return f ? f(args || {}) : Promise.reject('unbekannt ' + cmd);
    },
    transformCallback: () => 0,
  };
  const text = el => el.textContent.replace(/\s+/g, ' ').trim();
  const button = label => [...document.querySelectorAll('button')].find(x => text(x) === label);
  // Mausklick, wie der Browser ihn meldet: Druck, Loslassen, Klick mit Klickzahl `detail`
  // (el.click() liefert dagegen Klickzahl 0 wie die Tastatur).
  function mouseClick(el, detail, x = 0, y = 0) {
    const o = { bubbles: true, cancelable: true, clientX: x, clientY: y, button: 0 };
    el.dispatchEvent(new PointerEvent('pointerdown', { ...o, pointerType: 'mouse' }));
    el.dispatchEvent(new MouseEvent('mousedown', { ...o, detail }));
    el.dispatchEvent(new PointerEvent('pointerup', { ...o, pointerType: 'mouse' }));
    el.dispatchEvent(new MouseEvent('mouseup', { ...o, detail }));
    el.dispatchEvent(new MouseEvent('click', { ...o, detail }));
  }
  // Diagramm der Karte "Hochvoltakku": Zusammenfassung, Zellnummern der Balken je
  // Hervorhebung (data-cell, auch bei Luecken), Nummern an den Balken, Tooltip, berechnete
  // Farben, Umschalter (gesperrt [x]).
  function cellsChart(card) {
    const svg = card.querySelector('svg');
    const bars = [...svg.querySelectorAll('path.bar')];
    const of = tone => bars.filter(b => b.classList.contains(tone)).map(b => Number(b.dataset.cell));
    const plain = b => !['weak', 'warn', 'alarm'].some(t => b.classList.contains(t));
    const fill = tone => {
      const b = bars.find(x => (tone === 'normal' ? plain(x) : x.classList.contains(tone)));
      return b ? getComputedStyle(b).fill : null;
    };
    return {
      role: svg.getAttribute('role'),
      // Geschuetzte Leerzeichen wie in text() als einfache (die Momentaufnahme kaeme sonst
      // mit &nbsp; zurueck).
      label: svg.getAttribute('aria-label').replace(/\s+/g, ' '),
      bars: bars.length,
      weak: of('weak'), warn: of('warn'), alarm: of('alarm'),
      fills: { normal: fill('normal'), weak: fill('weak'), warn: fill('warn') },
      labels: [...svg.querySelectorAll('text.lab')].map(text),
      title: text(card.querySelector('.ct')),
      legend: text(card.querySelector('.legend')),
      // Tooltip Zeile fuer Zeile (Ueberschrift, dann Bezeichnung und Wert je Zeile).
      tip: card.querySelector('.tip') ? [...card.querySelector('.tip').children].map(text).join(' ') : null,
      checked: text(card.querySelector('.seg input:checked + span')),
      modes: [...card.querySelectorAll('.seg label')]
        .map(l => (l.querySelector('input').disabled ? '[x] ' : '[ ] ') + text(l)),
    };
  }
  function snap() {
    const q = sel => document.querySelector(sel);
    // Live-Region der Seite (Ladeanzeige); die des Einstellungsdialogs steht extra.
    const region = q('.sr-only[role=status]');
    const result = q('[role=dialog] [role=status]');
    const sw = q('[role=switch]');
    snaps.push({
      bar: q('.bar .conn') ? text(q('.bar .conn')) : null,
      barTitle: q('.bar .conn')?.getAttribute('title') ?? null,
      bubble: q('.speech') ? text(q('.speech')) : null,
      dash: q('.dash') ? text(q('.dash')) : null,
      // Bloecke der Seite von oben nach unten (erste Klasse je Element).
      top: q('.bar') ? [...q('.bar').parentElement.children].map(el => el.classList[0] ?? el.tagName) : [],
      // Knopfleiste allein (gesperrt [x]).
      actions: [...document.querySelectorAll('.actions button')].map(b => (b.disabled ? '[x] ' : '[ ] ') + text(b)),
      cwRole: sw?.getAttribute('role') ?? null,
      cwTag: sw?.tagName ?? null,
      cwLabel: sw?.getAttribute('aria-label') ?? null,
      hostPlaceholder: q('[role=dialog] input')?.getAttribute('placeholder') ?? null,
      hostValue: q('[role=dialog] input')?.value ?? null,
      busy: q('.busy') ? text(q('.busy')) : null,
      status: region ? text(region) : null,
      statusInBusy: !!q('.busy [role=status], .busy[role=status]'),
      toast: q('.toast') ? text(q('.toast')) : null,
      tyre: q('.tyre') ? text(q('.tyre')) : null,
      cells: q('.cells') ? text(q('.cells')) : null,
      charge: q('.charge') ? text(q('.charge')) : null,
      // Diagramme der Karte "Ladevorgaenge": Linienstuecke je Linie ("M" im Pfad), berechnete Farben.
      chargeChart: q('.charge svg') ? [...document.querySelectorAll('.charge svg')].map(svg => ({
        label: svg.getAttribute('aria-label'),
        lines: [...svg.querySelectorAll('path.line')].map(p => ({ cls: p.getAttribute('class'), parts: (p.getAttribute('d').match(/M/g) || []).length, stroke: getComputedStyle(p).stroke })),
      })) : [],
      cellsChart: q('.cells svg') ? cellsChart(q('.cells')) : null,
      // Karten der ersten Liste in ihrer Reihenfolge (Reifendruck, Hochvoltakku).
      listOrder: q('.list') ? [...q('.list').children].map(el => el.classList[0]) : [],
      focusClass: document.activeElement?.classList?.[0] ?? null,
      // Je Karte: Name, Knoepfe (gesperrt [x]) und der ganze Text.
      cards: [...document.querySelectorAll('.ecu')].map(c => ({
        name: text(c.querySelector('.nm')),
        buttons: [...c.querySelectorAll('button')].map(b => (b.disabled ? '[x] ' : '[ ] ') + text(b)),
        text: text(c),
      })),
      buttons: [...document.querySelectorAll('button')].map(b => (b.disabled ? '[x] ' : '[ ] ') + text(b)),
      calls: [...calls],
      clears: [...clears],
      dialog: q('[role=alertdialog]') ? text(q('[role=alertdialog]')) : null,
      dialogButtons: [...document.querySelectorAll('[role=alertdialog] button')].map(text),
      focus: document.activeElement?.tagName === 'BUTTON' ? text(document.activeElement) : null,
      focusTag: document.activeElement?.tagName ?? null,
      inert: !!q('[inert]'),
      // Kippschalter Nur-Lesen / CAN-Write: an, wenn aria-checked="true".
      cw: sw ? sw.getAttribute('aria-checked') === 'true' : null,
      settings: q('[role=dialog]') ? text(q('[role=dialog]')) : null,
      // Ergebnis des Verbindungstests im Dialog: Text der Live-Region, null ohne Region.
      settingsResult: result ? text(result) : null,
      settingsResultLive: result?.getAttribute('aria-live') ?? null,
      // Je smart-Zeichnung: faehrt sie (Ladeanzeige) und ihre berechneten Farben.
      cars: [...document.querySelectorAll('svg.car')].map(svg => {
        const fill = sel => getComputedStyle(svg.querySelector(sel)).fill;
        return { moving: svg.classList.contains('moving'), body: fill('.paint'), tridion: fill('.tridion'), roof: fill('.roof') };
      }),
      vehicleSaves: [...vehicleSaves],
    });
    let pre = document.getElementById('probe');
    if (!pre) {
      pre = document.createElement('pre');
      pre.id = 'probe';
      document.documentElement.appendChild(pre);
    }
    pre.textContent = 'PROBE' + JSON.stringify(snaps) + 'END';
  }
  for (const [ms, what] of scen.steps) {
    setTimeout(() => {
      if (what === 'snap') return snap();
      if (what === 'cw') return document.querySelector('.cw[role=switch]')?.click();
      if (what.startsWith('key:')) {
        const key = what.slice(4);
        return (document.activeElement ?? document.body)
          .dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
      }
      if (what.startsWith('press1:') || what.startsWith('press2:')) {
        const b = button(what.slice(7));
        if (b) return mouseClick(b, Number(what[5]));
        return calls.push('KNOPF FEHLT: ' + what);
      }
      if (what.startsWith('dblpoint:')) {
        // Doppelklick nahe der Oberkante des Knopfs; der zweite Klick 120 ms spaeter trifft,
        // was dann an dieser Stelle liegt.
        const b = button(what.slice(9));
        if (!b) return calls.push('KNOPF FEHLT: ' + what);
        const r = b.getBoundingClientRect();
        const x = r.left + r.width / 2, y = r.top + 2;
        mouseClick(b, 1, x, y);
        return setTimeout(() => {
          const hit = document.elementFromPoint(x, y);
          calls.push('hit:' + (hit ? (hit.closest('button') ? text(hit.closest('button')) : hit.className || hit.tagName) : 'nichts'));
          if (hit) mouseClick(hit, 2, x, y);
        }, 120);
      }
      if (what.startsWith('pick:') || what.startsWith('hex:')) {
        // Auswahl im Abschnitt "Dein smart": pick:<Gruppe>:<Name> klickt die Wahl mit diesem
        // Namen in der Gruppe, deren Ueberschrift so beginnt; hex:<Gruppe>:<#rrggbb> tippt
        // die Farbe ins Feld "Farbwert" des freien Farbwaehlers.
        const [kind, group, value] = what.split(':');
        const set = [...document.querySelectorAll('fieldset')]
          .find(f => text(f.querySelector('legend') ?? f).startsWith(group));
        if (!set) return calls.push('GRUPPE FEHLT: ' + what);
        if (kind === 'pick') {
          const label = [...set.querySelectorAll('label')].find(l => text(l) === value || l.title === value);
          if (label) return label.querySelector('input').click();
          return calls.push('WAHL FEHLT: ' + what);
        }
        const field = set.querySelector('input[type=text]');
        if (!field) return calls.push('HEXFELD FEHLT: ' + what);
        // Nur tippen, das Feld nicht verlassen (kein change): Auch so muss die Farbe gelten.
        field.value = value;
        return field.dispatchEvent(new Event('input', { bubbles: true }));
      }
      if (what.startsWith('cellhover:') || what === 'cellleave') {
        // Zeiger ueber die Mitte des Balkens dieser Zelle, bzw. aus dem Diagramm heraus.
        const svg = document.querySelector('.cells svg');
        if (!svg) return calls.push('DIAGRAMM FEHLT: ' + what);
        if (what === 'cellleave') return svg.dispatchEvent(new PointerEvent('pointerleave', { pointerType: 'mouse' }));
        const bar = svg.querySelector(`path.bar[data-cell="${what.slice(10)}"]`);
        if (!bar) return calls.push('BALKEN FEHLT: ' + what);
        const r = bar.getBoundingClientRect();
        return svg.dispatchEvent(new PointerEvent('pointermove', {
          bubbles: true, pointerType: 'mouse', clientX: r.left + r.width / 2, clientY: r.top + r.height / 2,
        }));
      }
      if (what.startsWith('mode:')) {
        const label = [...document.querySelectorAll('.cells .seg label')].find(l => text(l) === what.slice(5));
        if (label) return label.querySelector('input').click();
        return calls.push('WAHL FEHLT: ' + what);
      }
      if (what.startsWith('cellpick:')) {
        // Tastatur: Fokus auf den Zellwaehler, dann die Zelle waehlen wie mit den Pfeiltasten.
        const pick = document.querySelector('.cells input.pick');
        if (!pick) return calls.push('ZELLWAEHLER FEHLT: ' + what);
        pick.focus();
        pick.value = what.slice(9);
        return pick.dispatchEvent(new Event('input', { bubbles: true }));
      }
      if (what.startsWith('row:')) {
        // Zeile der Ladevorgangsliste (0-basiert).
        const row = document.querySelectorAll('.charge .row')[Number(what.slice(4))];
        if (row) return row.click();
        return calls.push('ZEILE FEHLT: ' + what);
      }
      if (what.startsWith('card:')) {
        // Knopf mit diesem Text in der Karte mit diesem Namen: card:<Name>:<Knopftext>.
        const [, name, label] = what.split(':');
        const card = [...document.querySelectorAll('.ecu')].find(c => text(c.querySelector('.nm')) === name);
        const btn = card && [...card.querySelectorAll('button')].find(x => text(x) === label);
        if (btn) return btn.click();
        return calls.push('KNOPF FEHLT: ' + what);
      }
      if (what.startsWith('clear:')) {
        // Loeschknopf der Karte mit diesem Namen.
        const card = [...document.querySelectorAll('.ecu')].find(c => text(c.querySelector('.nm')) === what.slice(6));
        const btn = card && [...card.querySelectorAll('button')].find(x => text(x) === 'Fehler löschen');
        if (btn) return btn.click();
        return calls.push('KNOPF FEHLT: ' + what);
      }
      const b = [...document.querySelectorAll('button')].find(x => text(x) === what);
      if (b) b.click(); else calls.push('KNOPF FEHLT: ' + what);
    }, ms);
  }
})();
