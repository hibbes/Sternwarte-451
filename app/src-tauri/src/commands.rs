use crate::befund;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use sternwarte451_core::{cells, data, dtc, ovms, rdks, status, times::Times};
use tauri::Manager;

#[derive(Serialize)]
#[serde(tag = "kind", content = "value")]
pub enum EcuState {
    Ok,
    Faults,
    Asleep,
    NoResponse,
    Nrc(u8),
    Error(String),
}

#[derive(Serialize)]
pub struct FaultOut {
    pub display: String,
    pub failure_type: u8,
    pub status: dtc::DtcStatus,
    pub description: Option<String>,
    pub is_generic: bool,
    pub is_kwp: bool,
    pub status_raw: u8,
    /// KWP: die zwei Rohbytes in Daimler-Schreibweise (DAS/Xentry), z.B. "D164".
    pub oem_hex: Option<String>,
    /// KWP: Deutung des statusOfDTC nach ISO 14230-3.
    pub status_text: Option<String>,
    /// Zeitangaben (km, Haeufigkeit, Fahrzyklen). Beim Fehlerlesen immer None (nicht
    /// abgefragt); die Oberflaeche setzt sie aus read_times ein.
    pub times: Option<Times>,
    /// DTC-Rohbytes als Hex (UDS 3, KWP 2 Byte), z.B. "0D28FB" oder "D164". Die
    /// Oberflaeche gibt sie fuer die Zeitabfrage an read_times zurueck.
    pub dtc_hex: String,
}

#[derive(Serialize)]
pub struct EcuReport {
    pub name: String,
    pub icon: String,
    pub address: String,
    pub state: EcuState,
    pub faults: Vec<FaultOut>,
    /// Bedienhinweis aus ecus.json (das Frontend zeigt ihn bei fehlender Antwort).
    pub hint: Option<String>,
    /// RDKS: eingelernte Sensor-IDs (Einlernliste, nicht Radposition), sonst leer.
    pub sensor_ids: Vec<String>,
    /// KWP-Modul: Zeitangaben nur ueber den experimentellen Mitschnitt, der voruebergehend
    /// aus ist (das Frontend sperrt den Knopf, das Backend lehnt ab).
    pub is_kwp: bool,
    /// Sicherheitsrelevant (ecus.json): Loeschen nur mit zweiter Rueckfrage, "Alle Fehler
    /// loeschen" ueberspringt das Modul.
    pub safety: bool,
    /// Nur lesen (Airbag): kein Loeschknopf, clear_dtc lehnt ab.
    pub read_only: bool,
    /// Rohantwort auf die Fehlerabfrage (190208 bzw. 1802FF00) als Hex ("04 A2 79 20 ..."),
    /// None ohne Antwort. Die Oberflaeche gibt sie fuer den Befund an clear_dtc zurueck.
    pub raw: Option<String>,
}

/// Ergebnis des Knopfs "Zeitangaben lesen" fuer EIN Modul.
#[derive(Serialize)]
pub struct TimesOut {
    /// Je angefragtem Fehler, in der Reihenfolge der Anfrage; leer, wenn nichts
    /// abgefragt wurde.
    pub times: Vec<Times>,
    /// Hinweis zur Zeitabfrage, z.B. wenn sie bei diesem Modul nicht lief.
    pub note: Option<String>,
}

/// Entscheidung in der Loeschsitzung: bekommt die frisch gelesenen Antworten und liefert,
/// was danach in dieselbe Sitzung geht (leer: nichts).
type Decide<'a> = dyn FnMut(&[ovms::OvmsResult]) -> Vec<ovms::Request> + 'a;

/// Zugriff auf den OVMS. Eigener Trait, damit die Ablauflogik ohne SSH testbar ist.
trait Bus {
    /// Alle obdii-Anfragen (tx, rx, Anfrage) in EINER SSH-Sitzung, Ergebnis je Anfrage in
    /// derselben Reihenfolge.
    fn session(&self, reqs: &[(u16, u16, &str)]) -> Vec<ovms::OvmsResult>;
    /// Loeschsitzung (ovms::guarded_session): Geschwindigkeit, bei Stillstand die
    /// Leseanfragen `reads`, noch einmal die Geschwindigkeit, dann entscheidet `decide`
    /// ueber den Rest (hoechstens `max_writes` Anfragen), alles in DERSELBEN Sitzung.
    fn clear_session(
        &self,
        reads: &[(u16, u16, &str)],
        max_writes: usize,
        decide: &mut Decide<'_>,
    ) -> ovms::Guarded;
    /// UDS-Zeitangaben aller Fehler in EINER Sitzung, Ergebnis je Fehler in Reihenfolge.
    fn times_uds(&self, tx: u16, rx: u16, dtcs: &[[u8; 3]]) -> Vec<Times>;
    /// EXPERIMENTELL: KWP-Zeitangaben ueber den Mitschnitt auf der SD-Karte, EINE Sitzung.
    fn times_kwp(&self, tx: u16, rx: u16, dtcs: &[(u8, u8)]) -> ovms::KwpTimes;
    /// Fahrzeugstatus (ovms::vehicle_status): EINE Sitzung, nur Metriken, kein CAN-Senden.
    fn status(&self) -> status::StatusReport;
}

impl Bus for ovms::OvmsConfig {
    fn session(&self, reqs: &[(u16, u16, &str)]) -> Vec<ovms::OvmsResult> {
        ovms::session(self, reqs)
    }
    fn clear_session(
        &self,
        reads: &[(u16, u16, &str)],
        max_writes: usize,
        decide: &mut Decide<'_>,
    ) -> ovms::Guarded {
        ovms::guarded_session(self, reads, max_writes, |a: &[ovms::OvmsResult]| decide(a))
    }
    fn times_uds(&self, tx: u16, rx: u16, dtcs: &[[u8; 3]]) -> Vec<Times> {
        ovms::read_times_uds(self, tx, rx, dtcs)
    }
    fn times_kwp(&self, tx: u16, rx: u16, dtcs: &[(u8, u8)]) -> ovms::KwpTimes {
        ovms::read_times_kwp(self, tx, rx, dtcs)
    }
    fn status(&self) -> status::StatusReport {
        ovms::vehicle_status(self)
    }
}

fn to_fault(d: dtc::DecodedDtc) -> FaultOut {
    let base = d.display.split('-').next().unwrap_or("").to_string();
    // smart-Klartext per vollem Code (Basis + Subcode/Failure-Type), sonst generisch per Basis.
    let smart = data::smart_desc(&format!("{base}{:02X}", d.failure_type));
    let generic = data::generic_desc(&base);
    let is_generic = generic.is_some();
    let description = smart.or(generic);
    FaultOut {
        display: d.display,
        failure_type: d.failure_type,
        status: d.status,
        description,
        is_generic,
        is_kwp: false,
        status_raw: 0,
        oem_hex: None,
        status_text: None,
        times: None,
        dtc_hex: hex(&d.dtc),
    }
}

/// Modul-key des RDKS in ecus.json und ecu_codes.json.
const RDKS_KEY: &str = "rdks";
/// Text fuer Codes eines Moduls mit eigener Tabelle, die dort nicht stehen. Globale
/// smart-Texte oder generische SAE-Texte waeren fuer diese herstellerspezifischen Codes
/// irrefuehrend: derselbe Code bedeutet in jedem Modul etwas anderes.
const ECU_UNKNOWN: &str =
    "Herstellerspezifisch, Bedeutung für dieses Steuergerät nicht hinterlegt.";
/// Hinweis, wenn Zeitangaben eines KWP-Moduls ohne den experimentellen Weg angefragt
/// werden (Oberflaechentext).
const KWP_TIMES_NOTE: &str =
    "Zeitangaben gibt es bei diesem Modul nur über den experimentellen Mitschnitt.";
/// Sicherheitsrunde S7: Der experimentelle KWP-Mitschnitt ist voruebergehend aus. Das
/// Mitschnitt-Skript (capture.rs) nutzt OvmsCommand.Exec mit Ausgabe plus print in einem
/// script eval ueber SSH; genau das loeste am 26.09. um 14:58 den Task-Watchdog "OVMS
/// DukTape" aus (Neustart des OVMS). Erst nach einem sicheren Umbau und einem Test am Auto
/// wieder einschalten. UDS-Zeitangaben (19 06 ueber den Poller) betrifft das nicht.
const KWP_CAPTURE_ENABLED: bool = false;
/// Meldung, solange der Mitschnitt aus ist (Oberflaechentext).
const KWP_CAPTURE_OFF_NOTE: &str = "Zeitangaben sind bei KWP-Modulen vorübergehend \
     abgeschaltet: Der experimentelle Mitschnitt, über den sie laufen, ließ das OVMS am 26.09. \
     neu starten. UDS-Module liefern ihre Zeitangaben weiter.";
/// Warnung, wenn der Mitschnitt-Logger nach dem Lesen noch lief (Oberflaechentext).
const LOGGER_LEFT_NOTE: &str = "Achtung: Der Mitschnitt auf dem OVMS ließ sich nicht stoppen \
     und läuft vielleicht noch. Am OVMS mit „can log list“ prüfen.";

/// Bytes als Hex ohne Leerzeichen ("0D28FB").
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect()
}

/// Bytes als Hex mit Leerzeichen ("04 A2 79 20"), wie ein Hexdump.
fn hex_spaced(b: &[u8]) -> String {
    b.iter()
        .map(|x| format!("{x:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// DTC aus dem Hex-Text der Oberflaeche; nur genau N Byte aus Hexziffern, damit nichts
/// anderes in einen OVMS-Befehl gelangt.
fn parse_dtc<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != 2 * N || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// KWP-Fehler fuers Frontend. Hat das Modul einen key mit eigener Tabelle in
/// ecu_codes.json (RDKS, SAM, ESP, Lenkung, Kombiinstrument), gilt nur deren Text, sonst der feste
/// neutrale Text: smart_codes.json sammelt Codes aller Module und traefe bei gleichem
/// Code die Bedeutung eines anderen Moduls (C1502 in Lenkung und ESP). Module ohne
/// eigene Tabelle: smart-451-Text, sonst generisch.
fn to_fault_kwp(key: Option<&str>, d: dtc::DecodedKwpDtc) -> FaultOut {
    let own_table = key.filter(|k| data::has_ecu_codes(k));
    let (description, is_generic) = match own_table {
        Some(k) => (
            Some(data::ecu_desc(k, &d.display).unwrap_or_else(|| ECU_UNKNOWN.to_string())),
            false,
        ),
        None => match data::smart_desc(&d.display) {
            Some(t) => (Some(t), false),
            None => {
                let generic = data::generic_desc(&d.display);
                let is_generic = generic.is_some();
                (generic, is_generic)
            }
        },
    };
    FaultOut {
        failure_type: 0,
        status: dtc::DtcStatus::default(),
        description,
        is_generic,
        is_kwp: true,
        status_raw: d.status_raw,
        status_text: Some(dtc::kwp_status_text(d.status_raw)),
        oem_hex: Some(d.oem_hex),
        display: d.display,
        times: None,
        dtc_hex: hex(&d.dtc),
    }
}

/// Anfragen, mit denen "Fehler auslesen" ein Modul liest, in dieser Reihenfolge.
/// UDS: 190208 (Statusmaske 0x08 = bestaetigt). KWP: 1081 (Session wecken, Antwort
/// egal), dann 1802FF00 (gespeicherte Fehler, ISO 14230-3), beim RDKS dazu 2101
/// (eingelernte Sensor-IDs). Alle stehen im Voraus fest: sie laufen in EINER Sitzung,
/// ohne Rueckfrage zwischen den Anfragen.
fn read_requests(e: &data::Ecu) -> Vec<&'static str> {
    match e.protocol {
        data::Protocol::Uds => vec!["190208"],
        data::Protocol::Kwp if is_rdks(e) => vec!["1081", "1802FF00", rdks::SENSOR_ID_REQUEST],
        data::Protocol::Kwp => vec!["1081", "1802FF00"],
    }
}

/// Die Anfragen `reqs` an das Modul `e`, als Teil einer Sitzung.
fn plan_for<'a>(e: &data::Ecu, reqs: &[&'a str]) -> Vec<(u16, u16, &'a str)> {
    reqs.iter().map(|r| (e.tx, e.rx, *r)).collect()
}

/// Ersatz fuer eine Antwort, die der Bus nicht geliefert hat.
fn no_answer() -> ovms::OvmsResult {
    ovms::OvmsResult::SshError("keine Antwort in der Sitzung".to_string())
}

/// Zustand und Fehler eines Moduls aus der Antwort auf 190208 (UDS) bzw. 1802FF00 (KWP).
fn faults_from(e: &data::Ecu, r: ovms::OvmsResult) -> (EcuState, Vec<FaultOut>) {
    match r {
        ovms::OvmsResult::Data(b) => {
            let faults: Vec<FaultOut> = match e.protocol {
                data::Protocol::Uds => dtc::parse_dtc_response(&b)
                    .into_iter()
                    .map(to_fault)
                    .collect(),
                data::Protocol::Kwp => dtc::parse_kwp_dtc_response(&b)
                    .into_iter()
                    .map(|d| to_fault_kwp(e.key.as_deref(), d))
                    .collect(),
            };
            let state = if faults.is_empty() {
                EcuState::Ok
            } else {
                EcuState::Faults
            };
            (state, faults)
        }
        ovms::OvmsResult::BusAsleep => (EcuState::Asleep, vec![]),
        ovms::OvmsResult::NoResponse => (EcuState::NoResponse, vec![]),
        ovms::OvmsResult::Nrc(n) => (EcuState::Nrc(n), vec![]),
        ovms::OvmsResult::SshError(m) => (EcuState::Error(m), vec![]),
    }
}

/// Karte eines Moduls aus den naechsten Antworten in `answers`, genau so vielen, wie
/// read_requests(e) Anfragen hat, in deren Reihenfolge. Keine Zeitangaben: die gibt es
/// nur auf Knopfdruck. Die RDKS-Sensor-IDs zaehlen nur zusammen mit der Fehlerliste:
/// ohne sie antwortet das Modul nicht (Zuendung aus).
fn report_from(e: &data::Ecu, answers: &mut impl Iterator<Item = ovms::OvmsResult>) -> EcuReport {
    let mut next = || answers.next().unwrap_or_else(no_answer);
    if e.protocol == data::Protocol::Kwp {
        next(); // 1081: nur Session wecken.
    }
    let answer = next();
    let raw = match &answer {
        ovms::OvmsResult::Data(b) => Some(hex_spaced(b)),
        _ => None,
    };
    let (state, faults) = faults_from(e, answer);
    let sensors = if is_rdks(e) { Some(next()) } else { None };
    let sensor_ids = match (&state, sensors) {
        (EcuState::Ok | EcuState::Faults, Some(ovms::OvmsResult::Data(b))) => {
            rdks::parse_sensor_ids(&b)
        }
        _ => vec![],
    };
    EcuReport {
        name: e.name.clone(),
        icon: e.icon.clone(),
        address: format!("0x{:X} / 0x{:X}", e.tx, e.rx),
        state,
        faults,
        hint: e.hint.clone(),
        sensor_ids,
        is_kwp: e.protocol == data::Protocol::Kwp,
        safety: e.safety,
        read_only: e.read_only,
        raw,
    }
}

fn is_rdks(e: &data::Ecu) -> bool {
    e.key.as_deref() == Some(RDKS_KEY)
}

/// Zeitangaben der Fehler `dtcs` (Hex wie FaultOut::dtc_hex) eines Moduls in genau EINEM
/// Zugriff auf das OVMS: UDS immer, KWP nur mit `experimental` und nur, solange der
/// Mitschnitt eingeschaltet ist (sonst Meldung, kein Zugriff). Liest die Fehler NICHT neu: das waeren weitere SSH-Sitzungen je Knopfdruck,
/// und bei inzwischen stillem Modul verschwaende die schon gezeigte Fehlerliste.
/// Ungueltige Codes gehen nicht ans OVMS und bleiben ohne Antwort.
fn times_report(bus: &impl Bus, e: &data::Ecu, dtcs: &[String], experimental: bool) -> TimesOut {
    match e.protocol {
        data::Protocol::Uds => TimesOut {
            times: ask_valid(dtcs, |d: &[[u8; 3]]| bus.times_uds(e.tx, e.rx, d)),
            note: None,
        },
        // Aus (S7): ablehnen, ohne das OVMS anzusprechen, auch wenn experimental verlangt ist.
        data::Protocol::Kwp if !KWP_CAPTURE_ENABLED => TimesOut {
            times: vec![],
            note: Some(KWP_CAPTURE_OFF_NOTE.to_string()),
        },
        data::Protocol::Kwp if experimental => kwp_capture_times(bus, e, dtcs),
        data::Protocol::Kwp => TimesOut {
            times: vec![],
            note: Some(KWP_TIMES_NOTE.to_string()),
        },
    }
}

/// KWP-Zeitangaben ueber den experimentellen Mitschnitt auf der SD-Karte, EINE Sitzung.
fn kwp_capture_times(bus: &impl Bus, e: &data::Ecu, dtcs: &[String]) -> TimesOut {
    let mut left_running = false;
    let times = ask_valid(dtcs, |d: &[[u8; 2]]| {
        let pairs: Vec<(u8, u8)> = d.iter().map(|[hi, lo]| (*hi, *lo)).collect();
        let r = bus.times_kwp(e.tx, e.rx, &pairs);
        left_running = r.logger_left_running;
        if !is_rdks(e) {
            return r.times;
        }
        // Nur beim RDKS sind die Zusatzbytes von U1162 bis U1165 eine Sensor-ID.
        pairs
            .iter()
            .zip(r.times)
            .map(|((hi, lo), t)| rdks::with_sensor(*hi, *lo, t))
            .collect()
    });
    TimesOut {
        times,
        note: left_running.then(|| LOGGER_LEFT_NOTE.to_string()),
    }
}

/// Fragt die gueltigen Codes (genau N Byte) ueber `read` ab, ein Aufruf fuer alle, und
/// liefert je Code in `dtcs` ein Ergebnis; ungueltige `Missing`. Ohne gueltigen Code
/// kein Aufruf.
fn ask_valid<const N: usize>(
    dtcs: &[String],
    read: impl FnOnce(&[[u8; N]]) -> Vec<Times>,
) -> Vec<Times> {
    let parsed: Vec<Option<[u8; N]>> = dtcs.iter().map(|s| parse_dtc::<N>(s)).collect();
    let valid: Vec<[u8; N]> = parsed.iter().flatten().copied().collect();
    if valid.is_empty() {
        return vec![Times::Missing; dtcs.len()];
    }
    let mut answers = read(&valid).into_iter();
    parsed
        .iter()
        .map(|p| match p {
            Some(_) => answers.next().unwrap_or(Times::Missing),
            None => Times::Missing,
        })
        .collect()
}

fn find_ecu(name: &str) -> Option<data::Ecu> {
    data::ecus().into_iter().find(|e| e.name == name)
}

// async: laeuft im Hintergrund statt im Hauptthread. Sonst blockiert die lange
// SSH-Abfrage das Fenster, und der Wayland-Compositor trennt die App (26.09.).
#[tauri::command(async)]
pub fn read_all(host: String, password: String) -> Vec<EcuReport> {
    let cfg = ovms::OvmsConfig { host, password };
    read_all_with(&cfg, &data::ecus())
}

/// "Fehler auslesen": alle Module in EINER Sitzung (frueher je Anfrage eine Anmeldung,
/// rund 21 nacheinander). Die Antworten ordnet ovms::session ueber die Kopfzeile zu.
fn read_all_with(bus: &impl Bus, ecus: &[data::Ecu]) -> Vec<EcuReport> {
    let plan: Vec<(u16, u16, &str)> = ecus
        .iter()
        .flat_map(|e| plan_for(e, &read_requests(e)))
        .collect();
    let mut answers = bus.session(&plan).into_iter();
    ecus.iter().map(|e| report_from(e, &mut answers)).collect()
}

/// Zeitangaben der Fehler EINES Moduls (Knopf "Zeitangaben lesen"). `dtcs` sind die
/// Codes der Karte (FaultOut::dtc_hex). Genau EINE SSH-Sitzung: UDS immer (19 06 ueber den
/// Poller). KWP liefe nur mit `experimental` ueber den Mitschnitt auf der SD-Karte; der ist
/// voruebergehend aus (KWP_CAPTURE_ENABLED, Sicherheitsrunde S7), bis dahin kommt fuer KWP
/// nur eine Meldung, ohne Zugriff auf das OVMS.
#[tauri::command(async)]
pub fn read_times(
    host: String,
    password: String,
    name: String,
    dtcs: Vec<String>,
    experimental: bool,
) -> TimesOut {
    let cfg = ovms::OvmsConfig { host, password };
    match find_ecu(&name) {
        Some(e) => times_report(&cfg, &e, &dtcs, experimental),
        None => TimesOut {
            times: vec![],
            note: Some(format!("Unbekanntes Steuergerät: {name}")),
        },
    }
}

/// Verbindungstest: liest die Status-Sitzung (vehicle_status) statt eine Anfrage an das BMS
/// zu senden, also kein CAN-Senden bei schlafendem Bus. Erreichbar heisst: die Sitzung
/// brachte mindestens eine erwartete Metrikzeile; sonst steht der Grund im Ergebnis. Beim
/// Start liefert so EINE Sitzung Verbindungszustand und Dashboard.
#[tauri::command(async)]
pub fn test_connection(host: String, password: String) -> status::StatusReport {
    let cfg = ovms::OvmsConfig { host, password };
    connection_status(&cfg)
}

/// Fahrzeugstatus fuer das Dashboard: Ladestand (Anzeige und echt), SOH, Gesamtkilometer
/// und ob das Auto wach ist, aus den Metriken des OVMS in EINER SSH-Sitzung, kein
/// CAN-Senden. Bei schlafendem Auto der letzte bekannte Stand.
#[tauri::command(async)]
pub fn vehicle_status(host: String, password: String) -> status::StatusReport {
    let cfg = ovms::OvmsConfig { host, password };
    connection_status(&cfg)
}

/// Kern von test_connection und vehicle_status: genau eine Status-Sitzung, sonst nichts.
fn connection_status(bus: &impl Bus) -> status::StatusReport {
    bus.status()
}

/// Reifendruck-Karte: letzter 0x2FF-Frame (re list), letzter bekannter Stand des Plugins
/// (v.t.pressure, v.t.alert) und Zuendung (v.e.on), alles in EINER SSH-Sitzung.
#[tauri::command(async)]
pub fn tyre_pressures(host: String, password: String) -> rdks::TyreReport {
    let cfg = ovms::OvmsConfig { host, password };
    ovms::tyre_pressures(&cfg)
}

/// Zellwerte des Hochvoltakkus: Spannung, Temperatur und Kapazitaet je Zelle und die
/// Kennzahlen des Packs aus den Metriken des OVMS (v.b.*, Zuendung, Laden, Laufzeit),
/// alles in EINER SSH-Sitzung, kein CAN-Senden.
#[tauri::command(async)]
pub fn cell_values(host: String, password: String) -> cells::CellReport {
    let cfg = ovms::OvmsConfig { host, password };
    ovms::cell_values(&cfg)
}

#[derive(Serialize)]
pub struct ClearOut {
    /// Modul, wie in ecus.json.
    pub name: String,
    pub ok: bool,
    /// Meldung ohne den Pfad des Befunds (der steht in `befund`).
    pub message: String,
    /// Frischer Stand des Moduls aus der Loeschsitzung; None, wenn die Karte bleiben soll,
    /// wie sie ist (abgelehnt, nichts gelesen).
    pub report: Option<EcuReport>,
    /// Pfad des Befunds, der in der Loeschsitzung vor dem Loeschen gespeichert wurde.
    pub befund: Option<String>,
}

impl ClearOut {
    /// Nicht geloescht, die Karte bleibt.
    fn refused(name: &str, message: String) -> Self {
        ClearOut {
            name: name.to_string(),
            ok: false,
            message,
            report: None,
            befund: None,
        }
    }
}

/// Die Karte, wie die Oberflaeche sie beim Loeschen mitschickt (EcuReport-JSON; weitere
/// Felder werden ignoriert). Geloescht wird nur, was sie zeigt; ihre Zeitangaben kommen in
/// den Befund.
#[derive(Deserialize, Default)]
pub struct CardIn {
    /// Modul (EcuReport::name); "Alle Fehler löschen" findet das Modul darueber.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub faults: Vec<FaultIn>,
}

/// Ein Fehler der Karte: Code (FaultOut::dtc_hex) und die Zeitangaben, falls gelesen.
#[derive(Deserialize)]
pub struct FaultIn {
    pub dtc_hex: String,
    #[serde(default)]
    pub times: Option<serde_json::Value>,
}

/// Befund vor dem Loeschen (JSON-Datei, Schluessel deutsch fuer Leser ohne die App).
#[derive(Serialize)]
pub struct Befund {
    art: &'static str,
    zeit_utc: String,
    geraet: String,
    adressen: String,
    protokoll: &'static str,
    /// Rohantwort auf die Fehlerabfrage in der Loeschsitzung, Hex.
    rohantwort: String,
    fehler: Vec<BefundFehler>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    sensor_ids: Vec<String>,
    hinweis: &'static str,
    programm: String,
    /// Zeitpunkt (Unix-Sekunden) fuer den Dateinamen.
    #[serde(skip)]
    secs: u64,
}

#[derive(Serialize)]
struct BefundFehler {
    code: String,
    /// KWP: Daimler-Schreibweise ("D164").
    daimler: Option<String>,
    /// DTC-Rohbytes ohne Status ("0D28FB", "D164").
    rohbytes: String,
    klartext: Option<String>,
    status: String,
    status_roh: String,
    /// Zeitangaben aus der Oberflaeche (Times-JSON), null wenn nicht gelesen.
    zeitangaben: Option<serde_json::Value>,
}

/// Gesetzte UDS-Statusbits in Worten, in Bitreihenfolge.
fn uds_status_text(s: &dtc::DtcStatus) -> String {
    let bits = [
        (s.test_failed, "Test fehlgeschlagen"),
        (
            s.test_failed_this_cycle,
            "in diesem Fahrzyklus fehlgeschlagen",
        ),
        (s.pending, "sporadisch"),
        (s.confirmed, "bestätigt"),
        (
            s.test_not_completed_since_clear,
            "seit dem Löschen nicht getestet",
        ),
        (s.test_failed_since_clear, "seit dem Löschen fehlgeschlagen"),
        (
            s.test_not_completed_this_cycle,
            "in diesem Fahrzyklus nicht getestet",
        ),
        (s.warning_indicator, "Warnlampe an"),
    ];
    let set: Vec<&str> = bits.iter().filter(|(on, _)| *on).map(|(_, t)| *t).collect();
    if set.is_empty() {
        "keine Statusbits gesetzt".to_string()
    } else {
        set.join(", ")
    }
}

/// Hex mit oder ohne Leerzeichen als Bytes; None bei allem anderen.
fn parse_hex(s: &str) -> Option<Vec<u8>> {
    let digits: String = s.split_whitespace().collect();
    if !digits.len().is_multiple_of(2) || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    (0..digits.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&digits[i..i + 2], 16).ok())
        .collect()
}

/// Befund aus der Antwort `raw` (Hex), die die Loeschsitzung eben gelesen hat: Codes,
/// Klartexte und Status dekodiert die App selbst (wie beim Auslesen), die Zeitangaben
/// stammen aus der Karte der Oberflaeche (gleicher Code), die Sensor-IDs aus derselben
/// Sitzung. `secs` ist der Zeitpunkt des Lesens.
fn befund_for(
    ecu: &data::Ecu,
    raw: &str,
    sensor_ids: &[String],
    card: &CardIn,
    secs: u64,
) -> Befund {
    let bytes = parse_hex(raw);
    let status_raw: Vec<u8> = match (&bytes, ecu.protocol) {
        (Some(b), data::Protocol::Uds) => dtc::parse_dtc_response(b)
            .iter()
            .map(|d| d.status_raw)
            .collect(),
        (Some(b), data::Protocol::Kwp) => dtc::parse_kwp_dtc_response(b)
            .iter()
            .map(|d| d.status_raw)
            .collect(),
        (None, _) => vec![],
    };
    let faults = match bytes {
        Some(b) => faults_from(ecu, ovms::OvmsResult::Data(b)).1,
        None => vec![],
    };
    let fehler = faults
        .into_iter()
        .zip(status_raw)
        .map(|(f, st)| BefundFehler {
            zeitangaben: card
                .faults
                .iter()
                .find(|c| c.dtc_hex.eq_ignore_ascii_case(&f.dtc_hex))
                .and_then(|c| c.times.clone()),
            status: f
                .status_text
                .clone()
                .unwrap_or_else(|| uds_status_text(&f.status)),
            status_roh: format!("{st:02X}"),
            code: f.display,
            daimler: f.oem_hex,
            rohbytes: f.dtc_hex,
            klartext: f.description,
        })
        .collect();
    Befund {
        art: "Befund vor dem Löschen des Fehlerspeichers",
        zeit_utc: befund::utc_stamp(secs).0,
        geraet: ecu.name.clone(),
        adressen: format!("0x{:X} / 0x{:X}", ecu.tx, ecu.rx),
        protokoll: match ecu.protocol {
            data::Protocol::Uds => "UDS",
            data::Protocol::Kwp => "KWP2000",
        },
        rohantwort: raw.to_string(),
        fehler,
        sensor_ids: sensor_ids.to_vec(),
        hinweis: "Gelesen in der Löschsitzung, unmittelbar vor dem Löschversuch. Ob \
                  gelöscht wurde, meldet die App. Zeitangaben nur, wenn sie in der App \
                  gelesen wurden; Kilometer auf 16 km genau.",
        programm: format!("Sternwarte 451ED {}", env!("CARGO_PKG_VERSION")),
        secs,
    }
}

/// Meldung, wenn die Loeschsitzung keinen Stillstand fand (Oberflaechentext).
fn not_standing(s: &ovms::Standstill) -> String {
    let why = match s {
        ovms::Standstill::Moving(v) => format!("Das OVMS meldet {v}."),
        ovms::Standstill::Unknown(r) if r.is_empty() => {
            "Die Geschwindigkeit (v.p.speed) ist nicht lesbar.".to_string()
        }
        ovms::Standstill::Unknown(r) => {
            format!("Die Geschwindigkeit (v.p.speed) ist nicht lesbar ({r}).")
        }
        ovms::Standstill::Stopped => String::new(),
    };
    format!("Nur am stehenden Fahrzeug: {why} Nichts gelöscht.")
}

/// Speichert einen Befund und liefert seinen Pfad.
type Store<'a> = dyn FnMut(&data::Ecu, &Befund) -> Result<String, String> + 'a;

/// Jetzt, in Unix-Sekunden (Zeit des Befunds).
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Ordner der Befunde im App-Datenverzeichnis.
fn befund_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|d| d.join("befunde"))
        .map_err(|e| format!("kein App-Datenverzeichnis: {e}"))
}

/// Befund als JSON-Datei in `dir` (`<Zeitstempel>_<Geraet>.json`), Pfad als Text.
fn save_into(dir: &Result<PathBuf, String>, ecu: &data::Ecu, b: &Befund) -> Result<String, String> {
    let dir = dir.as_ref().map_err(Clone::clone)?;
    let json = serde_json::to_string_pretty(b).map_err(|e| e.to_string())?;
    let stamp = befund::utc_stamp(b.secs).1;
    befund::save(dir, &stamp, &ecu.name, &json).map(|p| p.display().to_string())
}

/// Loescht den Fehlerspeicher EINES Steuergeraets (Schreibzugriff!). Das Frontend
/// gibt den Modulnamen weiter; tx/rx/Protokoll kommen aus data::ecus().
/// `confirm_safety`: die zweite Rueckfrage fuer sicherheitsrelevante Module ist bestaetigt.
/// `card`: die Karte der Oberflaeche. Geloescht wird nur, was sie zeigt (clear_run); der
/// Befund kommt ins App-Datenverzeichnis (`befunde/`), ohne ihn wird nicht geloescht.
#[tauri::command(async)]
pub fn clear_dtc(
    app: tauri::AppHandle,
    host: String,
    password: String,
    name: String,
    confirm_safety: bool,
    card: CardIn,
) -> ClearOut {
    let cfg = ovms::OvmsConfig { host, password };
    clear_named(
        &cfg,
        &name,
        confirm_safety,
        &card,
        befund_dir(&app),
        &now_secs,
    )
}

/// clear_dtc ohne Tauri: Modul per Name, Befunde nach `dir`, Zeit aus `clock`.
fn clear_named(
    bus: &impl Bus,
    name: &str,
    confirm_safety: bool,
    card: &CardIn,
    dir: Result<PathBuf, String>,
    clock: &dyn Fn() -> u64,
) -> ClearOut {
    let Some(ecu) = find_ecu(name) else {
        return ClearOut::refused(name, format!("Unbekanntes Steuergerät: {name}"));
    };
    clear_with(
        bus,
        &ecu,
        confirm_safety,
        card,
        clock,
        &mut |e: &data::Ecu, b: &Befund| save_into(&dir, e, b),
    )
}

/// EIN Modul loeschen: Sicherheitsrelevante Module nur mit `confirm_safety` (die zweite
/// Rueckfrage), Nur-Lese-Module (Airbag) nie; in beiden Faellen geht nichts ans OVMS.
/// Sonst clear_run mit diesem einen Modul.
fn clear_with(
    bus: &impl Bus,
    ecu: &data::Ecu,
    confirm_safety: bool,
    card: &CardIn,
    clock: &dyn Fn() -> u64,
    store: &mut Store<'_>,
) -> ClearOut {
    if ecu.read_only {
        return ClearOut::refused(
            &ecu.name,
            format!(
                "{} wird nur gelesen, Löschen ist hier gesperrt. Nichts gelöscht.",
                ecu.name
            ),
        );
    }
    if ecu.safety && !confirm_safety {
        return ClearOut::refused(
            &ecu.name,
            format!(
                "{} ist sicherheitsrelevant: Löschen nur nach der zweiten Rückfrage. Nichts \
                 gelöscht.",
                ecu.name
            ),
        );
    }
    let mut run = clear_run(bus, &[(ecu, card)], clock, store);
    match run.error {
        Some(e) => ClearOut::refused(&ecu.name, e),
        None => run.results.remove(0),
    }
}

/// Ergebnis von "Alle Fehler löschen": je Karte ein Ergebnis in deren Reihenfolge, oder
/// `error`, wenn die Sitzung gar nichts geloescht hat (dann nur die abgelehnten Karten).
#[derive(Serialize)]
pub struct ClearAllOut {
    pub results: Vec<ClearOut>,
    pub error: Option<String>,
}

/// "Alle Fehler löschen": alle Karten `cards` in EINER SSH-Sitzung (clear_run), statt je
/// Modul eine eigene Anmeldung. Befunde ins App-Datenverzeichnis wie bei clear_dtc.
#[tauri::command(async)]
pub fn clear_all(
    app: tauri::AppHandle,
    host: String,
    password: String,
    cards: Vec<CardIn>,
) -> ClearAllOut {
    let cfg = ovms::OvmsConfig { host, password };
    let dir = befund_dir(&app);
    clear_all_with(&cfg, &cards, &now_secs, &mut |e: &data::Ecu, b: &Befund| {
        save_into(&dir, e, b)
    })
}

/// clear_all ohne Tauri. Sicherheitsrelevante, Nur-Lese- und unbekannte Module lehnt das
/// Backend selbst ab, sie gehen nie ans OVMS (sicherheitsrelevante nur einzeln, mit der
/// zweiten Rueckfrage). Ohne loeschbares Modul keine Sitzung.
fn clear_all_with(
    bus: &impl Bus,
    cards: &[CardIn],
    clock: &dyn Fn() -> u64,
    store: &mut Store<'_>,
) -> ClearAllOut {
    let mut refused: Vec<Option<ClearOut>> = Vec::new();
    let mut found: Vec<(data::Ecu, &CardIn)> = Vec::new();
    for card in cards {
        let name = &card.name;
        let no = |m: String| Some(ClearOut::refused(name, m));
        refused.push(match find_ecu(name) {
            None => no(format!("Unbekanntes Steuergerät: {name}")),
            Some(e) if e.read_only => no(format!(
                "{name} wird nur gelesen, Löschen ist hier gesperrt. Nichts gelöscht."
            )),
            Some(e) if e.safety => no(format!(
                "{name} ist sicherheitsrelevant: nur einzeln löschen. Nichts gelöscht."
            )),
            Some(e) => {
                found.push((e, card));
                None
            }
        });
    }
    let only_refused = |refused: Vec<Option<ClearOut>>| refused.into_iter().flatten().collect();
    if found.is_empty() {
        return ClearAllOut {
            results: only_refused(refused),
            error: None,
        };
    }
    let targets: Vec<(&data::Ecu, &CardIn)> = found.iter().map(|(e, c)| (e, *c)).collect();
    let run = clear_run(bus, &targets, clock, store);
    if run.error.is_some() {
        return ClearAllOut {
            results: only_refused(refused),
            error: run.error,
        };
    }
    let mut done = run.results.into_iter();
    ClearAllOut {
        results: refused
            .into_iter()
            .filter_map(|r| r.or_else(|| done.next()))
            .collect(),
        error: None,
    }
}

/// Ergebnis eines Loeschlaufs: je Modul ein ClearOut in der Reihenfolge der Anfrage, oder
/// `error`, wenn gar nichts geloescht wurde (kein Stillstand, Befund nicht gespeichert);
/// dann ist `results` leer.
struct RunOut {
    results: Vec<ClearOut>,
    error: Option<String>,
}

/// Was die Loeschsitzung nach dem frischen Lesen mit einem Modul tut.
enum Verdict {
    /// Fehlerspeicher nicht gelesen: nicht loeschen, die Karte bleibt.
    NotRead(String),
    /// Neue Eintraege seit dem Auslesen: nicht loeschen, die Karte zeigt den neuen Stand.
    Changed(EcuReport, String),
    /// Befund gespeichert (Pfad): loeschen.
    Saved(String),
}

/// Zustand einer Karte in Worten (fuer "nicht gelesen").
fn state_words(s: &EcuState) -> String {
    match s {
        EcuState::Ok | EcuState::Faults => "gelesen".to_string(),
        EcuState::Asleep => "Bus schläft".to_string(),
        EcuState::NoResponse => "keine Antwort".to_string(),
        EcuState::Nrc(n) => format!("abgelehnt, NRC 0x{n:02X}"),
        EcuState::Error(m) => m.clone(),
    }
}

/// Sitzungswechsel (nur KWP) und Loeschbefehl eines Moduls.
fn clear_steps(e: &data::Ecu) -> Vec<&'static str> {
    let mut steps = match e.protocol {
        data::Protocol::Kwp => vec!["1092"],
        data::Protocol::Uds => vec![],
    };
    steps.push(data::clear_request(e.protocol));
    steps
}

/// Loeschen in EINER Sitzung, nur am stehenden Fahrzeug und nur, was die Karte zeigt: Die
/// Sitzung liest v.p.speed, dann den Fehlerspeicher jedes Moduls neu (wie read_all), dann
/// noch einmal v.p.speed (ovms::guarded_session). Danach je Modul: Nicht gelesen oder mit
/// Eintraegen, die die Karte nicht zeigt, wird nicht geloescht. Sonst wird zuerst der
/// Befund aus der frischen Antwort gespeichert (`store`, Zeit aus `clock`); scheitert das
/// bei einem Modul, geht gar nichts mehr raus. Erst dann folgen je Modul Sitzungswechsel
/// (1092, nur KWP; wie in Dimitrie78s Fork vor 14FF00), Loeschbefehl (14FF00 bzw.
/// 14FFFFFF) und Nachlesen wie read_all (beim RDKS mit Sensor-IDs), in derselben Sitzung.
/// Das RDKS (N88) laeuft bewusst denselben Weg: 1092 -> 50 92, 14FF00 -> 54 FF 00, danach
/// 1802FF00 leer (live bestaetigt am 26.09.2026, Zuendung an).
fn clear_run(
    bus: &impl Bus,
    targets: &[(&data::Ecu, &CardIn)],
    clock: &dyn Fn() -> u64,
    store: &mut Store<'_>,
) -> RunOut {
    let reads: Vec<(u16, u16, &str)> = targets
        .iter()
        .flat_map(|(e, _)| plan_for(e, &read_requests(e)))
        .collect();
    let max_writes = targets
        .iter()
        .map(|(e, _)| clear_steps(e).len() + read_requests(e).len())
        .sum();
    let mut verdicts: Vec<Verdict> = Vec::new();
    let mut save_error: Option<String> = None;
    let guarded = bus.clear_session(&reads, max_writes, &mut |answers: &[ovms::OvmsResult]| {
        let mut answers = answers.iter().cloned();
        let secs = clock();
        let mut writes = Vec::new();
        for (ecu, card) in targets {
            let fresh = report_from(ecu, &mut answers);
            let verdict = match &fresh.raw {
                None => Verdict::NotRead(format!(
                    "{}: Fehlerspeicher nicht gelesen ({}). Nichts gelöscht.",
                    ecu.name,
                    state_words(&fresh.state)
                )),
                Some(raw) => {
                    let new: Vec<&str> = fresh
                        .faults
                        .iter()
                        .filter(|f| {
                            !card
                                .faults
                                .iter()
                                .any(|c| c.dtc_hex.eq_ignore_ascii_case(&f.dtc_hex))
                        })
                        .map(|f| f.display.as_str())
                        .collect();
                    if new.is_empty() {
                        let b = befund_for(ecu, raw, &fresh.sensor_ids, card, secs);
                        match store(ecu, &b) {
                            Ok(path) => Verdict::Saved(path),
                            Err(e) => {
                                save_error = Some(e);
                                return Vec::new();
                            }
                        }
                    } else {
                        let message = format!(
                            "{}: Seit dem Auslesen steht mehr im Fehlerspeicher ({}). Nichts \
                             gelöscht; die Karte zeigt jetzt den neuen Stand.",
                            ecu.name,
                            new.join(", ")
                        );
                        Verdict::Changed(fresh, message)
                    }
                }
            };
            if matches!(verdict, Verdict::Saved(_)) {
                let steps = clear_steps(ecu);
                for r in steps.iter().chain(read_requests(ecu).iter()) {
                    writes.push((ecu.tx, ecu.rx, r.to_string()));
                }
            }
            verdicts.push(verdict);
        }
        writes
    });
    if guarded.standstill != ovms::Standstill::Stopped {
        return RunOut {
            results: vec![],
            error: Some(not_standing(&guarded.standstill)),
        };
    }
    if let Some(e) = save_error {
        return RunOut {
            results: vec![],
            error: Some(format!(
                "Befund nicht gespeichert ({e}). Nichts gelöscht: Ohne Befund löscht die App \
                 nicht."
            )),
        };
    }
    let mut answers = guarded.results.into_iter();
    let results = targets
        .iter()
        .zip(verdicts)
        .map(|((ecu, _), verdict)| match verdict {
            Verdict::NotRead(message) => ClearOut::refused(&ecu.name, message),
            Verdict::Changed(fresh, message) => ClearOut {
                report: Some(fresh),
                ..ClearOut::refused(&ecu.name, message)
            },
            Verdict::Saved(path) => {
                let steps = clear_steps(ecu);
                // Nur die Antwort auf den Loeschbefehl zaehlt, nicht die auf 1092.
                let cleared = answers.nth(steps.len() - 1).unwrap_or_else(no_answer);
                let why = match cleared {
                    ovms::OvmsResult::Data(_) => None,
                    ovms::OvmsResult::BusAsleep => Some("Bus schläft. Zündung an?".to_string()),
                    ovms::OvmsResult::NoResponse => {
                        Some("Keine Antwort vom Steuergerät.".to_string())
                    }
                    // Eine NRC ist eine Antwort: gesendet wurde, am OVMS fehlt also nichts.
                    ovms::OvmsResult::Nrc(n) => Some(format!(
                        "Das Steuergerät lehnt das Löschen ab (NRC 0x{n:02X}). Zündung an?"
                    )),
                    ovms::OvmsResult::SshError(m) => Some(format!("Fehler: {m}")),
                };
                ClearOut {
                    name: ecu.name.clone(),
                    ok: why.is_none(),
                    message: match why {
                        None => format!("{} gelöscht.", ecu.name),
                        Some(w) => format!("{} nicht gelöscht. {w}", ecu.name),
                    },
                    report: Some(report_from(ecu, &mut answers)),
                    befund: Some(path),
                }
            }
        })
        .collect();
    RunOut {
        results,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use sternwarte451_core::times::TimeInfo;

    // Echte RDKS-Antworten vom 26.09.2026 (SID vom OVMS abgestreift).
    // 1802FF00: vier Fehler B2279, U1131, U1165, U1164, Status je 0x20.
    const RDKS_FAULTS: [u8; 13] = [
        0x04, 0xA2, 0x79, 0x20, 0xD1, 0x31, 0x20, 0xD1, 0x65, 0x20, 0xD1, 0x64, 0x20,
    ];
    // 2101: vier eingelernte Sensor-IDs.
    const RDKS_SENSORS: [u8; 16] = [
        0x00, 0x5C, 0xB3, 0x8E, 0x00, 0x5C, 0xC7, 0x91, 0x00, 0x5C, 0xD2, 0xA4, 0x00, 0x5C, 0xE8,
        0x9B,
    ];
    /// Text fuer Codes eines Moduls mit eigener Tabelle, die dort nicht stehen.
    const UNKNOWN_TEXT: &str =
        "Herstellerspezifisch, Bedeutung für dieses Steuergerät nicht hinterlegt.";

    /// OVMS-Attrappe: feste Daten-Antworten je Anfrage (Schluessel "<TX> <Anfrage>" oder
    /// nur die Anfrage; alles andere laeuft in den Timeout wie bei Zuendung aus), feste
    /// Fehlerantworten, feste Zeitangaben und ein Protokoll jedes Zugriffs.
    struct FakeBus {
        data: Vec<(&'static str, Vec<u8>)>,
        fails: Vec<(&'static str, ovms::OvmsResult)>,
        times: Vec<Times>,
        /// Der Mitschnitt meldet einen Logger, der nach dem Stopp noch laeuft.
        logger_left: bool,
        /// Stillstand, den die Loeschsitzung liest (beide Messungen).
        speed: ovms::Standstill,
        /// Antworten, die nach einem erfolgreichen Loeschbefehl (14...) gelten.
        after: Vec<(&'static str, Vec<u8>)>,
        cleared: Cell<bool>,
        calls: RefCell<Vec<String>>,
        /// Anzahl der SSH-Sitzungen.
        logins: Cell<usize>,
    }

    impl FakeBus {
        fn new(data: Vec<(&'static str, Vec<u8>)>) -> Self {
            Self::with_times(data, vec![])
        }
        fn with_times(data: Vec<(&'static str, Vec<u8>)>, times: Vec<Times>) -> Self {
            FakeBus {
                data,
                fails: vec![],
                times,
                logger_left: false,
                speed: ovms::Standstill::Stopped,
                after: vec![],
                cleared: Cell::new(false),
                calls: RefCell::new(vec![]),
                logins: Cell::new(0),
            }
        }
        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }
        fn logins(&self) -> usize {
            self.logins.get()
        }
        /// Antwort auf eine Anfrage innerhalb einer Sitzung.
        fn answer(&self, tx: u16, req_hex: &str) -> ovms::OvmsResult {
            let call = format!("{tx:X} {req_hex}");
            self.calls.borrow_mut().push(call.clone());
            // Der Schluessel mit Modul geht dem ohne vor.
            for key in [call.as_str(), req_hex] {
                if let Some((_, r)) = self.fails.iter().find(|(k, _)| *k == key) {
                    return r.clone();
                }
                if self.cleared.get() {
                    if let Some((_, b)) = self.after.iter().find(|(k, _)| *k == key) {
                        return ovms::OvmsResult::Data(b.clone());
                    }
                }
                if let Some((_, b)) = self.data.iter().find(|(k, _)| *k == key) {
                    if req_hex.starts_with("14") {
                        self.cleared.set(true);
                    }
                    return ovms::OvmsResult::Data(b.clone());
                }
            }
            ovms::OvmsResult::NoResponse
        }
    }

    impl Bus for FakeBus {
        fn session(&self, reqs: &[(u16, u16, &str)]) -> Vec<ovms::OvmsResult> {
            self.logins.set(self.logins.get() + 1);
            reqs.iter().map(|(tx, _, r)| self.answer(*tx, r)).collect()
        }
        fn clear_session(
            &self,
            reads: &[(u16, u16, &str)],
            max_writes: usize,
            decide: &mut Decide<'_>,
        ) -> ovms::Guarded {
            self.logins.set(self.logins.get() + 1);
            self.calls.borrow_mut().push("v.p.speed".into());
            if self.speed != ovms::Standstill::Stopped {
                return ovms::Guarded {
                    standstill: self.speed.clone(),
                    results: vec![],
                };
            }
            let answers: Vec<ovms::OvmsResult> =
                reads.iter().map(|(tx, _, r)| self.answer(*tx, r)).collect();
            self.calls.borrow_mut().push("v.p.speed".into());
            let writes = decide(&answers);
            assert!(
                writes.len() <= max_writes,
                "{} > {max_writes}",
                writes.len()
            );
            ovms::Guarded {
                standstill: ovms::Standstill::Stopped,
                results: writes
                    .iter()
                    .map(|(tx, _, r)| self.answer(*tx, r))
                    .collect(),
            }
        }
        fn times_uds(&self, tx: u16, _rx: u16, dtcs: &[[u8; 3]]) -> Vec<Times> {
            let asked: Vec<String> = dtcs.iter().map(|d| hex(d)).collect();
            self.calls
                .borrow_mut()
                .push(format!("{tx:X} times_uds {}", asked.join(",")));
            self.times.clone()
        }
        fn times_kwp(&self, tx: u16, _rx: u16, dtcs: &[(u8, u8)]) -> ovms::KwpTimes {
            let asked: Vec<String> = dtcs.iter().map(|(h, l)| hex(&[*h, *l])).collect();
            self.calls
                .borrow_mut()
                .push(format!("{tx:X} times_kwp {}", asked.join(",")));
            ovms::KwpTimes {
                times: self.times.clone(),
                logger_left_running: self.logger_left,
            }
        }
        fn status(&self) -> status::StatusReport {
            self.logins.set(self.logins.get() + 1);
            self.calls.borrow_mut().push("status".into());
            status_asleep()
        }
    }

    fn ecu(needle: &str) -> data::Ecu {
        data::ecus()
            .into_iter()
            .find(|e| e.name.contains(needle))
            .unwrap_or_else(|| panic!("{needle} fehlt"))
    }

    /// "Fehler auslesen" fuer genau ein Modul.
    fn report(bus: &impl Bus, needle: &str) -> EcuReport {
        let mut r = read_all_with(bus, &[ecu(needle)]);
        assert_eq!(r.len(), 1);
        r.remove(0)
    }

    /// OVMS-Attrappe, die eine echte Sitzungsausgabe vom 26.09. zurueckgibt, gleich was
    /// gefragt wird; zugeordnet wird wie im Betrieb (ovms::results_from_session).
    struct TranscriptBus(&'static str);

    impl Bus for TranscriptBus {
        fn session(&self, reqs: &[(u16, u16, &str)]) -> Vec<ovms::OvmsResult> {
            ovms::results_from_session(self.0, reqs)
        }
        fn clear_session(
            &self,
            reads: &[(u16, u16, &str)],
            _max_writes: usize,
            decide: &mut Decide<'_>,
        ) -> ovms::Guarded {
            let writes = decide(&self.session(reads));
            let reqs: Vec<(u16, u16, &str)> = writes
                .iter()
                .map(|(tx, rx, r)| (*tx, *rx, r.as_str()))
                .collect();
            ovms::Guarded {
                standstill: ovms::Standstill::Stopped,
                results: self.session(&reqs),
            }
        }
        fn times_uds(&self, _tx: u16, _rx: u16, _dtcs: &[[u8; 3]]) -> Vec<Times> {
            panic!("keine Zeitangaben")
        }
        fn times_kwp(&self, _tx: u16, _rx: u16, _dtcs: &[(u8, u8)]) -> ovms::KwpTimes {
            panic!("keine Zeitangaben")
        }
        fn status(&self) -> status::StatusReport {
            panic!("kein Fahrzeugstatus")
        }
    }

    // Echte Mehrbefehls-Sitzungen vom 26.09.2026 (app/core/testdata, ohne FIN-Zeilen).
    const SESSION_READ: &str = include_str!("../../core/testdata/ovms_read_session.txt");
    const SESSION_CLEAR: &str = include_str!("../../core/testdata/ovms_clear_session.txt");
    const SESSION_PROBE: &str = include_str!("../../core/testdata/ovms_probe_session.txt");

    fn kwp(display: &str, oem_hex: &str, status_raw: u8) -> dtc::DecodedKwpDtc {
        let b = u16::from_str_radix(oem_hex, 16).unwrap().to_be_bytes();
        dtc::DecodedKwpDtc {
            display: display.into(),
            status_raw,
            oem_hex: oem_hex.into(),
            dtc: b,
        }
    }

    fn info(first_km: u32, last_km: u32, count: u8, cycles: u8) -> TimeInfo {
        TimeInfo {
            first_km,
            last_km,
            count,
            cycles_since_last: cycles,
            cycles_saturated: cycles == 0xFF,
            lead_raw: 0,
            sensor_id: None,
            wheel: None,
            extra_raw: String::new(),
            more_raw: String::new(),
        }
    }

    /// RDKS mit den vier echten Fehlern und den Sensor-IDs.
    fn rdks_bus(times: Vec<Times>) -> FakeBus {
        FakeBus::with_times(
            vec![
                ("1081", vec![0x81]),
                ("1802FF00", RDKS_FAULTS.to_vec()),
                ("2101", RDKS_SENSORS.to_vec()),
            ],
            times,
        )
    }

    /// Generische KWP-Zeitangaben der vier RDKS-Fehler, wie read_times_kwp sie liefert
    /// (Mitschnitt 26.09.): Sensorfeld noch roh, U1131 ohne Antwort.
    fn rdks_kwp_times() -> Vec<Times> {
        vec![
            Times::Stored(TimeInfo {
                lead_raw: 1,
                ..info(79152, 80416, 16, 13)
            }),
            Times::Missing,
            Times::Stored(TimeInfo {
                extra_raw: "005CD2A4".into(),
                ..info(79312, 80208, 17, 77)
            }),
            Times::Stored(TimeInfo {
                extra_raw: "005CE89B".into(),
                ..info(79328, 80432, 19, 10)
            }),
        ]
    }

    #[test]
    fn rdks_fault_uses_module_text_daimler_code_and_status_text() {
        let f = to_fault_kwp(Some("rdks"), kwp("U1164", "D164", 0x20));
        let desc = f.description.clone().unwrap_or_default();
        assert!(desc.contains("hinten links"), "falscher Text: {desc}");
        assert!(!f.is_generic);
        assert_eq!(f.oem_hex.as_deref(), Some("D164"));
        assert_eq!(
            f.status_text.as_deref(),
            Some("gespeichert, aktuell nicht vorhanden")
        );
        assert_eq!(f.status_raw, 0x20);
        assert!(f.is_kwp);
    }

    #[test]
    fn rdks_fault_without_module_text_gets_fixed_text_not_generic_sae() {
        // U0121 hat nur einen generischen SAE-Text, der fuer das RDKS nicht gilt.
        assert!(data::generic_desc("U0121").is_some());
        assert!(data::smart_desc("U0121").is_none());
        for (code, oem) in [("U0121", "C121"), ("B2279", "A279")] {
            let f = to_fault_kwp(Some("rdks"), kwp(code, oem, 0x20));
            assert_eq!(f.description.as_deref(), Some(UNKNOWN_TEXT), "{code}");
            assert!(!f.is_generic, "{code}");
        }
    }

    #[test]
    fn rdks_fault_ignores_global_smart_text() {
        // smart_codes.json sammelt Codes ANDERER Module (Klima, SAM, Kombi ...). Beim RDKS
        // gelten nur die eigenen Modultexte, sonst der feste Text.
        assert!(data::smart_desc("U0100").is_some());
        let f = to_fault_kwp(Some("rdks"), kwp("U0100", "C100", 0x20));
        assert_eq!(f.description.as_deref(), Some(ECU_UNKNOWN));
        assert!(!f.is_generic);
    }

    #[test]
    fn module_with_own_table_uses_only_its_own_texts() {
        // C1502 steht global (smart_codes.json) mit dem Text der Lenkung. Das ESP hat eine
        // eigene Tabelle und bekommt seinen eigenen Text, nie den eines anderen Moduls.
        assert!(data::smart_desc("C1502").is_some_and(|t| t.contains("300")));
        let esp = to_fault_kwp(Some("esp"), kwp("C1502", "5502", 0x30));
        let d = esp.description.unwrap_or_default();
        assert!(d.contains("Variantencodierung"), "{d}");
        assert!(!esp.is_generic);
        let eps = to_fault_kwp(Some("eps"), kwp("C1502", "5502", 0x30));
        assert!(eps.description.unwrap_or_default().contains("0x300"));
        let sam = to_fault_kwp(Some("sam"), kwp("B1720", "9720", 0x20));
        assert!(sam
            .description
            .unwrap_or_default()
            .contains("Schlüsselbatterie"));
    }

    #[test]
    fn module_with_own_table_gets_neutral_text_for_unlisted_code() {
        // U0100 hat einen globalen smart-Text (anderes Modul) und einen SAE-Text, U0121
        // nur einen SAE-Text. Beides gilt fuer Module mit eigener Tabelle nicht.
        assert!(data::smart_desc("U0100").is_some() && data::generic_desc("U0100").is_some());
        for key in ["rdks", "sam", "esp", "eps"] {
            for (code, oem) in [("U0100", "C100"), ("U0121", "C121")] {
                let f = to_fault_kwp(Some(key), kwp(code, oem, 0x20));
                assert_eq!(f.description.as_deref(), Some(UNKNOWN_TEXT), "{key} {code}");
                assert!(!f.is_generic, "{key} {code}");
            }
        }
    }

    #[test]
    fn key_without_own_table_behaves_like_no_key() {
        // Ein key ohne Tabelle in ecu_codes.json aendert nichts: smart-Text, sonst SAE.
        let f = to_fault_kwp(Some("klima"), kwp("B1088", "9088", 0x20));
        assert_eq!(f.description, data::smart_desc("B1088"));
        assert!(!f.is_generic);
        let f = to_fault_kwp(Some("klima"), kwp("U0121", "C121", 0x20));
        assert_eq!(f.description, data::generic_desc("U0121"));
        assert!(f.is_generic);
    }

    #[test]
    fn kwp_fault_of_other_module_keeps_generic_text_and_gets_no_rdks_text() {
        let f = to_fault_kwp(None, kwp("U0121", "C121", 0xE0));
        assert_eq!(f.description, data::generic_desc("U0121"));
        assert!(f.is_generic);
        assert_eq!(f.oem_hex.as_deref(), Some("C121"));
        assert_eq!(
            f.status_text.as_deref(),
            Some("aktuell vorhanden; Warnlampe angefordert")
        );
        // Der RDKS-Text zu U1164 gilt nur fuers RDKS.
        assert_eq!(
            to_fault_kwp(None, kwp("U1164", "D164", 0x20)).description,
            None
        );
    }

    #[test]
    fn read_all_rdks_reads_sensor_ids_over_poller_but_no_times() {
        // Fehler lesen liest keine Zeitangaben mehr (kein Mitschnitt), beim RDKS nur
        // zusaetzlich die Sensor-IDs ueber den normalen Poller-Weg (2101).
        let bus = rdks_bus(rdks_kwp_times());
        let r = report(&bus, "RDKS");
        assert!(matches!(r.state, EcuState::Faults));
        assert_eq!(bus.calls(), ["6B8 1081", "6B8 1802FF00", "6B8 2101"]);
        assert_eq!(bus.logins(), 1, "eine Sitzung");
        assert_eq!(r.sensor_ids, ["05CB38E", "05CC791", "05CD2A4", "05CE89B"]);
        let codes: Vec<&str> = r.faults.iter().map(|f| f.display.as_str()).collect();
        assert_eq!(codes, ["B2279", "U1131", "U1165", "U1164"]);
        assert!(r.faults.iter().all(|f| f.times.is_none()));
        assert_eq!(r.faults[0].description.as_deref(), Some(UNKNOWN_TEXT));
        assert!(r.is_kwp);
        assert!(r.hint.unwrap_or_default().contains("Zündung"));
    }

    #[test]
    fn rdks_without_faults_still_reads_sensor_ids() {
        let bus = FakeBus::new(vec![
            ("1081", vec![0x81]),
            ("1802FF00", vec![0x00]),
            ("2101", RDKS_SENSORS.to_vec()),
        ]);
        let r = report(&bus, "RDKS");
        assert!(matches!(r.state, EcuState::Ok));
        assert_eq!(bus.calls(), ["6B8 1081", "6B8 1802FF00", "6B8 2101"]);
        assert_eq!(r.sensor_ids.len(), 4);
        assert!(r.faults.is_empty());
    }

    #[test]
    fn rdks_without_fault_list_shows_no_sensor_ids() {
        // Zuendung aus: das RDKS schweigt, 1802FF00 laeuft in den Timeout. 2101 steht in
        // derselben Sitzung (kein Nachfragen je Antwort), zaehlt aber nur zusammen mit
        // der Fehlerliste, auch wenn darauf etwas kam.
        let bus = FakeBus::new(vec![("2101", RDKS_SENSORS.to_vec())]);
        let r = report(&bus, "RDKS");
        assert!(matches!(r.state, EcuState::NoResponse));
        assert_eq!(bus.calls(), ["6B8 1081", "6B8 1802FF00", "6B8 2101"]);
        assert_eq!(bus.logins(), 1);
        assert!(r.sensor_ids.is_empty());
        assert!(r.hint.unwrap_or_default().contains("Zündung"));
    }

    #[test]
    fn rdks_silent_on_2101_keeps_faults() {
        // Zuendung zwischen Fehlerliste und Sensor-IDs aus: die Karte bleibt bei den Fehlern.
        let bus = FakeBus::new(vec![
            ("1081", vec![0x81]),
            ("1802FF00", RDKS_FAULTS.to_vec()),
        ]);
        let r = report(&bus, "RDKS");
        assert!(matches!(r.state, EcuState::Faults));
        assert_eq!(bus.calls(), ["6B8 1081", "6B8 1802FF00", "6B8 2101"]);
        assert_eq!(r.faults.len(), 4);
        assert!(r.sensor_ids.is_empty());
    }

    #[test]
    fn other_kwp_module_gets_no_rdks_requests() {
        // Klima mit B1088 (Rohbytes 90 88), wie live am 20.08.
        let bus = FakeBus::new(vec![
            ("1081", vec![0x81]),
            ("1802FF00", vec![0x01, 0x90, 0x88, 0x20]),
            ("2101", RDKS_SENSORS.to_vec()),
        ]);
        let r = report(&bus, "Klima");
        assert_eq!(bus.calls(), ["7A2 1081", "7A2 1802FF00"]);
        assert!(r.sensor_ids.is_empty());
        assert_eq!(r.hint, None);
        assert_eq!(r.faults[0].description, data::smart_desc("B1088"));
        assert_eq!(r.faults[0].oem_hex.as_deref(), Some("9088"));
        assert!(r.is_kwp);
    }

    #[test]
    fn kombi_and_klima_read_b1101_with_their_own_meaning() {
        // B1101 (Rohbytes 91 01): im Kombiinstrument der CAN-C-Bus, in der Klima der
        // PTC-Temperatursensor. Gleicher Code, anderes Steuergeraet.
        let fault = vec![0x01, 0x91, 0x01, 0x20];
        let bus = kwp_bus(&fault);
        let ki = report(&bus, "Kombiinstrument");
        let d = ki.faults[0].description.clone().unwrap_or_default();
        assert!(d.contains("CAN-C") && !d.contains("PTC"), "{d}");
        let bus = kwp_bus(&fault);
        let klima = report(&bus, "Klima");
        let d = klima.faults[0].description.clone().unwrap_or_default();
        assert!(d.contains("PTC"), "{d}");
    }

    // Echte Antworten auf 1802FF00 vom 26.09.2026 (SID vom OVMS abgestreift).
    const SAM_FAULTS: [u8; 4] = [0x01, 0x97, 0x20, 0x20];
    const EPS_FAULTS: [u8; 7] = [0x02, 0x55, 0x02, 0x30, 0x55, 0x11, 0x30];

    fn kwp_bus(faults: &[u8]) -> FakeBus {
        FakeBus::new(vec![
            ("1081", vec![0x81]),
            ("1802FF00", faults.to_vec()),
            ("2101", RDKS_SENSORS.to_vec()),
        ])
    }

    #[test]
    fn sam_esp_eps_read_like_other_kwp_modules() {
        // Session wecken, Fehler lesen, sonst nichts (kein 2101 wie beim RDKS).
        let bus = kwp_bus(&SAM_FAULTS);
        let r = report(&bus, "SAM");
        assert_eq!(bus.calls(), ["7A0 1081", "7A0 1802FF00"]);
        assert!(matches!(r.state, EcuState::Faults));
        assert!(r.is_kwp && r.sensor_ids.is_empty());
        assert_eq!(r.faults[0].display, "B1720");
        assert_eq!(r.faults[0].oem_hex.as_deref(), Some("9720"));
        let d = r.faults[0].description.clone().unwrap_or_default();
        assert!(d.contains("Schlüsselbatterie"), "{d}");
        assert_eq!(r.address, "0x7A0 / 0x7A1");

        let bus = kwp_bus(&[0x00]);
        let r = report(&bus, "ESP");
        assert_eq!(bus.calls(), ["784 1081", "784 1802FF00"]);
        assert!(matches!(r.state, EcuState::Ok));

        let bus = kwp_bus(&EPS_FAULTS);
        let r = report(&bus, "EPS");
        assert_eq!(bus.calls(), ["796 1081", "796 1802FF00"]);
        let codes: Vec<&str> = r.faults.iter().map(|f| f.display.as_str()).collect();
        assert_eq!(codes, ["C1502", "C1511"]);
        assert!(r.faults.iter().all(|f| f.status_raw == 0x30));
        let d = r.faults[0].description.clone().unwrap_or_default();
        assert!(d.contains("0x300") && !d.contains("Variante"), "{d}");
        assert_eq!(
            r.faults[0].status_text.as_deref(),
            Some("gespeichert, aktuell nicht vorhanden")
        );
    }

    #[test]
    fn sam_esp_eps_silent_without_ignition_show_hint() {
        for (needle, tx) in [("SAM", "7A0"), ("ESP", "784"), ("EPS", "796")] {
            let bus = FakeBus::new(vec![]);
            let r = report(&bus, needle);
            assert!(matches!(r.state, EcuState::NoResponse), "{needle}");
            assert_eq!(
                bus.calls(),
                [format!("{tx} 1081"), format!("{tx} 1802FF00")],
                "{needle}"
            );
            assert_eq!(
                r.hint.as_deref(),
                Some("Antwortet nur bei eingeschalteter Zündung."),
                "{needle}"
            );
        }
    }

    // NLG6 (UDS) mit zwei Fehlern: P0D28-FB (echt, 26.09.) und U0100-00, Status 0x28.
    fn nlg6_bus(times: Vec<Times>) -> FakeBus {
        FakeBus::with_times(
            vec![(
                "190208",
                vec![0xFF, 0x0D, 0x28, 0xFB, 0x28, 0xC1, 0x00, 0x00, 0x28],
            )],
            times,
        )
    }

    fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn times_uds_one_bus_call_for_the_given_faults() {
        // Genau EIN Zugriff je Knopfdruck: die Zeitangaben der Fehler, die die Karte schon
        // zeigt. Kein erneutes Fehlerlesen (das waeren weitere SSH-Sitzungen), auch ohne
        // experimental.
        let t0 = Times::Stored(TimeInfo {
            lead_raw: 1,
            ..info(80432, 80432, 9, 40)
        });
        let bus = nlg6_bus(vec![t0.clone(), Times::NotStored]);
        let r = times_report(&bus, &ecu("NLG6"), &strings(&["0D28FB", "C10000"]), false);
        assert_eq!(bus.calls(), ["61A times_uds 0D28FB,C10000"]);
        assert_eq!(r.times, [t0, Times::NotStored]);
        assert_eq!(r.note, None);
    }

    #[test]
    fn times_kwp_without_experimental_sends_nothing_and_says_why() {
        let bus = FakeBus::with_times(vec![], vec![Times::NotStored]);
        let r = times_report(&bus, &ecu("Klima"), &strings(&["9088"]), false);
        assert!(bus.calls().is_empty(), "{:?}", bus.calls());
        assert!(r.times.is_empty());
        assert!(
            r.note.as_deref().unwrap_or("").contains("experimentell"),
            "{:?}",
            r.note
        );
    }

    #[test]
    fn times_kwp_experimental_refused_while_capture_is_off() {
        // Sicherheitsrunde S7: Der Mitschnitt nutzt OvmsCommand.Exec mit Ausgabe plus print
        // in einem script eval; das liess am 26.09. den Watchdog des OVMS zuschlagen. Bis zu
        // einem sicheren Umbau lehnt das Backend ab, auch wenn die Oberflaeche es verlangt.
        for needle in ["Klima", "RDKS", "SAM", "ESP"] {
            let bus = FakeBus::with_times(vec![], vec![Times::NotStored]);
            let r = times_report(&bus, &ecu(needle), &strings(&["9088"]), true);
            assert!(bus.calls().is_empty(), "{needle}: {:?}", bus.calls());
            assert!(r.times.is_empty(), "{needle}");
            let note = r.note.unwrap_or_default();
            assert!(
                note.contains("vorübergehend abgeschaltet"),
                "{needle}: {note}"
            );
            assert!(note.contains("UDS"), "{needle}: {note}");
            assert!(!note.contains("harmlos"), "{note}");
        }
    }

    #[test]
    fn times_uds_still_read_while_kwp_capture_is_off() {
        let bus = nlg6_bus(vec![Times::NotStored]);
        let r = times_report(&bus, &ecu("NLG6"), &strings(&["0D28FB"]), true);
        assert_eq!(bus.calls(), ["61A times_uds 0D28FB"]);
        assert_eq!(r.times, [Times::NotStored]);
    }

    // Der Mitschnitt-Weg selbst bleibt fuer den spaeteren Umbau erhalten und getestet.
    #[test]
    fn times_kwp_capture_rdks_one_call_gets_sensor_and_wheel() {
        // Kein 1081, kein 1802FF00, kein 2101 in eigenen Sitzungen: das Mitschnitt-Skript
        // weckt das Modul und prueft die Antwort selbst, in derselben Sitzung.
        let bus = rdks_bus(rdks_kwp_times());
        let dtcs = strings(&["A279", "D131", "D165", "D164"]);
        let r = kwp_capture_times(&bus, &ecu("RDKS"), &dtcs);
        assert_eq!(bus.calls(), ["6B8 times_kwp A279,D131,D165,D164"]);
        assert_eq!(r.times[1], Times::Missing);
        let Times::Stored(d164) = &r.times[3] else {
            panic!("D164 ohne Zeitangaben: {:?}", r.times[3]);
        };
        assert_eq!(d164.sensor_id.as_deref(), Some("05CE89B"));
        assert_eq!(d164.wheel.as_deref(), Some("hinten links"));
        assert_eq!(d164.extra_raw, "");
        assert_eq!((d164.first_km, d164.last_km), (79328, 80432));
        let Times::Stored(a279) = &r.times[0] else {
            panic!("A279 ohne Zeitangaben");
        };
        assert_eq!(a279.wheel, None);
        assert_eq!(r.note, None);
    }

    #[test]
    fn times_kwp_capture_other_module_gets_no_wheel() {
        // Gleicher Code D164 an der Klima: kein Rad, keine Sensor-ID, Zusatz bleibt roh.
        let bus = FakeBus::with_times(
            vec![],
            vec![Times::Stored(TimeInfo {
                extra_raw: "005CE89B".into(),
                ..info(1, 2, 3, 4)
            })],
        );
        let r = kwp_capture_times(&bus, &ecu("Klima"), &strings(&["D164"]));
        assert_eq!(bus.calls(), ["7A2 times_kwp D164"]);
        let Times::Stored(t) = &r.times[0] else {
            panic!("ohne Zeitangaben");
        };
        assert_eq!((t.wheel.as_deref(), t.sensor_id.as_deref()), (None, None));
        assert_eq!(t.extra_raw, "005CE89B");
    }

    #[test]
    fn times_kwp_capture_logger_left_running_gives_warning() {
        let mut bus = FakeBus::with_times(vec![], vec![Times::Missing]);
        bus.logger_left = true;
        let r = kwp_capture_times(&bus, &ecu("Klima"), &strings(&["9088"]));
        let note = r.note.unwrap_or_default();
        assert!(note.contains("can log list"), "{note}");
    }

    #[test]
    fn times_without_valid_faults_asks_nothing() {
        let bus = nlg6_bus(vec![Times::NotStored]);
        assert!(times_report(&bus, &ecu("NLG6"), &[], true).times.is_empty());
        assert!(kwp_capture_times(&bus, &ecu("RDKS"), &[]).times.is_empty());
        assert!(bus.calls().is_empty(), "{:?}", bus.calls());
        // Nur gueltige Codes der passenden Laenge gehen ans OVMS; die anderen ohne Antwort.
        let dtcs = strings(&["0D28FB", "D164", "0D28FG", "0d28fb;x", "C10000"]);
        let bus = nlg6_bus(vec![Times::NotStored, Times::Rejected(0x31)]);
        let r = times_report(&bus, &ecu("NLG6"), &dtcs, false);
        assert_eq!(bus.calls(), ["61A times_uds 0D28FB,C10000"]);
        assert_eq!(
            r.times,
            [
                Times::NotStored,
                Times::Missing,
                Times::Missing,
                Times::Missing,
                Times::Rejected(0x31)
            ]
        );
    }

    #[test]
    fn report_json_matches_frontend_contract() {
        // Feldnamen, die src/lib/types.ts erwartet.
        let r = report(&rdks_bus(vec![]), "RDKS");
        let v = serde_json::to_value(&r).expect("serialisierbar");
        assert!(v["hint"].as_str().unwrap_or("").contains("Zündung"));
        assert_eq!(v["sensor_ids"][3], "05CE89B");
        assert_eq!(v["is_kwp"], true);
        let f = &v["faults"][3];
        assert_eq!(f["oem_hex"], "D164");
        assert_eq!(f["status_text"], "gespeichert, aktuell nicht vorhanden");
        // Code fuer die Zeitabfrage, so wie read_times ihn zurueckbekommt.
        assert_eq!(f["dtc_hex"], "D164");
        assert!(f["times"].is_null(), "Fehler lesen ohne Zeitabfrage");
        let nlg6 = serde_json::to_value(report(&nlg6_bus(vec![]), "NLG6")).unwrap();
        assert_eq!(nlg6["faults"][0]["dtc_hex"], "0D28FB");

        let dtcs = strings(&["A279", "D131", "D165", "D164"]);
        let out = kwp_capture_times(&rdks_bus(rdks_kwp_times()), &ecu("RDKS"), &dtcs);
        let v = serde_json::to_value(&out).expect("serialisierbar");
        assert!(v["note"].is_null());
        let t = &v["times"][3];
        assert_eq!(t["kind"], "Stored");
        assert_eq!(t["value"]["first_km"], 79328);
        assert_eq!(t["value"]["last_km"], 80432);
        assert_eq!(t["value"]["count"], 19);
        assert_eq!(t["value"]["cycles_since_last"], 10);
        assert_eq!(t["value"]["cycles_saturated"], false);
        assert_eq!(t["value"]["sensor_id"], "05CE89B");
        assert_eq!(t["value"]["wheel"], "hinten links");
        assert_eq!(t["value"]["extra_raw"], "");
        assert_eq!(t["value"]["more_raw"], "");
        assert_eq!(t["value"]["lead_raw"], 0);
        assert_eq!(v["times"][1]["kind"], "Missing");
    }

    /// Alle 23 Anfragen von "Fehler auslesen" in der Reihenfolge der Module.
    const READ_ALL_CALLS: [&str; 23] = [
        "7E7 190208",
        "7E5 190208",
        "7E6 190208",
        "61A 190208",
        "75A 190208",
        "782 1081",
        "782 1802FF00",
        "788 1081",
        "788 1802FF00",
        "7A2 1081",
        "7A2 1802FF00",
        "62D 190208",
        "6B8 1081",
        "6B8 1802FF00",
        "6B8 2101",
        "7A0 1081",
        "7A0 1802FF00",
        "784 1081",
        "784 1802FF00",
        "796 1081",
        "796 1802FF00",
        "7A4 1081",
        "7A4 1802FF00",
    ];

    #[test]
    fn read_all_reads_every_module_in_one_session() {
        // Frueher je Anfrage eine Anmeldung (21 nacheinander), jetzt EINE Sitzung.
        let bus = FakeBus::new(vec![
            ("190208", vec![0xFF]),
            (
                "61A 190208",
                vec![0xFF, 0x0D, 0x28, 0xFB, 0x28, 0xC1, 0x00, 0x00, 0x28],
            ),
            ("1081", vec![]),
            ("1802FF00", vec![0x00]),
            ("6B8 1802FF00", RDKS_FAULTS.to_vec()),
            ("6B8 2101", RDKS_SENSORS.to_vec()),
            ("796 1802FF00", EPS_FAULTS.to_vec()),
        ]);
        let r = read_all_with(&bus, &data::ecus());
        assert_eq!(bus.logins(), 1, "eine Sitzung fuer alle Module");
        assert_eq!(bus.calls(), READ_ALL_CALLS);
        let names: Vec<String> = data::ecus().into_iter().map(|e| e.name).collect();
        assert_eq!(r.iter().map(|e| e.name.clone()).collect::<Vec<_>>(), names);
        let faults: Vec<(&str, usize)> = r
            .iter()
            .filter(|e| matches!(e.state, EcuState::Faults))
            .map(|e| (e.address.as_str(), e.faults.len()))
            .collect();
        assert_eq!(
            faults,
            [
                ("0x61A / 0x483", 2),
                ("0x6B8 / 0x4F8", 4),
                ("0x796 / 0x797", 2)
            ]
        );
        let ok = r.iter().filter(|e| matches!(e.state, EcuState::Ok)).count();
        assert_eq!(ok, 11);
        let with_ids: Vec<&str> = r
            .iter()
            .filter(|e| !e.sensor_ids.is_empty())
            .map(|e| e.address.as_str())
            .collect();
        assert_eq!(with_ids, ["0x6B8 / 0x4F8"]);
    }

    #[test]
    fn read_all_real_probe_session() {
        // Echter Auszug: SAM mit B1720, ESP ohne Fehler, Lenkung mit C1502 und C1511.
        let r = read_all_with(
            &TranscriptBus(SESSION_PROBE),
            &[ecu("SAM"), ecu("ESP"), ecu("EPS")],
        );
        let codes: Vec<Vec<&str>> = r
            .iter()
            .map(|e| e.faults.iter().map(|f| f.display.as_str()).collect())
            .collect();
        assert_eq!(codes, [vec!["B1720"], vec![], vec!["C1502", "C1511"]]);
        assert!(matches!(r[1].state, EcuState::Ok));
        assert!(r[2].faults.iter().all(|f| f.status_raw == 0x30));
    }

    #[test]
    fn read_all_real_read_session_kwp_modules() {
        // Echte Sitzung (Kombi, Schalthebel, Klima, RDKS). Auf 2101 kam dort keine
        // Antwort: das RDKS bleibt bei seiner Fehlerliste, ohne Sensor-IDs.
        let r = read_all_with(
            &TranscriptBus(SESSION_READ),
            &[
                ecu("Kombiinstrument"),
                ecu("Schalthebel"),
                ecu("Klima"),
                ecu("RDKS"),
            ],
        );
        assert!(matches!(r[0].state, EcuState::Ok));
        assert!(matches!(r[1].state, EcuState::Ok));
        let klima: Vec<&str> = r[2].faults.iter().map(|f| f.display.as_str()).collect();
        assert_eq!(klima, ["B1088", "B1084"]);
        assert!(matches!(r[3].state, EcuState::Ok));
        assert!(r[3].sensor_ids.is_empty());
    }

    #[test]
    fn read_all_session_failure_marks_every_module() {
        // Falsches Passwort: keine Kopfzeile, alle Karten "Fehler", keine Panik.
        let r = read_all_with(
            &TranscriptBus("Permission denied (password).\n"),
            &data::ecus(),
        );
        assert_eq!(r.len(), 14);
        for e in &r {
            assert!(
                matches!(&e.state, EcuState::Error(m) if m.contains("Permission denied")),
                "{}",
                e.name
            );
        }
    }

    /// Attrappe, die weniger Antworten liefert als gefragt (Vertragsbruch des Bus). Die
    /// Leseanfragen der Loeschsitzung bekommen je eine leere Fehlerliste.
    struct ShortBus;

    impl Bus for ShortBus {
        fn session(&self, _reqs: &[(u16, u16, &str)]) -> Vec<ovms::OvmsResult> {
            vec![ovms::OvmsResult::Data(vec![0xFF])]
        }
        fn clear_session(
            &self,
            reads: &[(u16, u16, &str)],
            _max_writes: usize,
            decide: &mut Decide<'_>,
        ) -> ovms::Guarded {
            let answers = vec![ovms::OvmsResult::Data(vec![0x00]); reads.len()];
            let _ = decide(&answers);
            ovms::Guarded {
                standstill: ovms::Standstill::Stopped,
                results: vec![ovms::OvmsResult::Data(vec![0xFF])],
            }
        }
        fn times_uds(&self, _tx: u16, _rx: u16, _dtcs: &[[u8; 3]]) -> Vec<Times> {
            vec![]
        }
        fn times_kwp(&self, _tx: u16, _rx: u16, _dtcs: &[(u8, u8)]) -> ovms::KwpTimes {
            ovms::KwpTimes {
                times: vec![],
                logger_left_running: false,
            }
        }
        fn status(&self) -> status::StatusReport {
            panic!("kein Fahrzeugstatus")
        }
    }

    /// Zeit, zu der die Attrappe den Befund stempelt (26.09.2026 08:39:14 UTC).
    const NOW: u64 = 1_790_411_954;
    fn clock() -> u64 {
        NOW
    }

    /// Pfad, den die Attrappe des Befund-Speicherns meldet.
    const BEFUND: &str = "befunde/2026-09-26_08-39-14_Test.json";

    /// Befund-Speichern, das immer gelingt (fuer Tests des Loeschablaufs).
    fn saved(_: &data::Ecu, _: &Befund) -> Result<String, String> {
        Ok(BEFUND.to_string())
    }

    /// Loescht das Modul `needle` mit der Karte `card`; das Speichern gelingt.
    fn clear(bus: &impl Bus, needle: &str, confirm: bool, card: &CardIn) -> ClearOut {
        clear_with(bus, &ecu(needle), confirm, card, &clock, &mut saved)
    }

    /// Leere Karte (ohne Fehler), passend zu einer leeren Fehlerliste im Modul.
    fn empty() -> CardIn {
        CardIn::default()
    }

    /// Eigener, leerer Ordner je Test im Temp-Verzeichnis.
    fn scratch(name: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("sternwarte-clear-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// Die Karte, wie die Oberflaeche sie an clear_dtc gibt (EcuReport als JSON).
    fn card_of(r: &EcuReport) -> CardIn {
        serde_json::from_value(serde_json::to_value(r).unwrap()).expect("Karte lesbar")
    }

    #[test]
    fn too_few_answers_give_errors_not_a_panic() {
        let r = read_all_with(&ShortBus, &data::ecus());
        assert_eq!(r.len(), 14);
        assert!(matches!(r[0].state, EcuState::Ok));
        assert!(r[1..].iter().all(|e| matches!(e.state, EcuState::Error(_))));
        let c = clear(&ShortBus, "Klima", false, &empty());
        assert!(!c.ok);
        assert!(matches!(c.report.unwrap().state, EcuState::Error(_)));
    }

    #[test]
    fn clear_kwp_reads_clears_and_rereads_in_one_session() {
        let bus = FakeBus::new(vec![
            ("1092", vec![]),
            ("14FF00", vec![0xFF, 0x00]),
            ("1081", vec![]),
            ("1802FF00", vec![0x00]),
        ]);
        let r = clear(&bus, "Klima", false, &empty());
        assert_eq!(bus.logins(), 1, "eine Sitzung");
        assert_eq!(
            bus.calls(),
            [
                "v.p.speed",
                "7A2 1081",
                "7A2 1802FF00",
                "v.p.speed",
                "7A2 1092",
                "7A2 14FF00",
                "7A2 1081",
                "7A2 1802FF00"
            ]
        );
        assert!(r.ok);
        assert_eq!(r.name, "Klimaregelung");
        assert!(matches!(r.report.unwrap().state, EcuState::Ok));
    }

    #[test]
    fn clear_rdks_rereads_faults_and_sensor_ids_in_the_same_session() {
        let bus = FakeBus::new(vec![
            ("14FF00", vec![0xFF, 0x00]),
            ("1802FF00", vec![0x00]),
            ("2101", RDKS_SENSORS.to_vec()),
        ]);
        let r = clear(&bus, "RDKS", false, &empty());
        assert_eq!(bus.logins(), 1);
        assert_eq!(
            bus.calls(),
            [
                "v.p.speed",
                "6B8 1081",
                "6B8 1802FF00",
                "6B8 2101",
                "v.p.speed",
                "6B8 1092",
                "6B8 14FF00",
                "6B8 1081",
                "6B8 1802FF00",
                "6B8 2101"
            ]
        );
        assert!(r.ok);
        assert_eq!(r.report.unwrap().sensor_ids.len(), 4);
    }

    #[test]
    fn clear_uds_one_session() {
        let bus = FakeBus::new(vec![("14FFFFFF", vec![]), ("190208", vec![0xFF])]);
        let r = clear(&bus, "NLG6", false, &empty());
        assert_eq!(bus.logins(), 1);
        assert_eq!(
            bus.calls(),
            [
                "v.p.speed",
                "61A 190208",
                "v.p.speed",
                "61A 14FFFFFF",
                "61A 190208"
            ]
        );
        assert!(r.ok);
        assert!(matches!(r.report.unwrap().state, EcuState::Ok));
    }

    #[test]
    fn clear_failure_reports_why_and_shows_fresh_state() {
        // Die Zeitueberschreitung beim Loeschen ist kein Erfolg; die Karte zeigt den Stand
        // aus derselben Sitzung (Nachlesen). Die Meldung nennt das Modul.
        let bus = FakeBus::new(vec![("1802FF00", vec![0x00])]);
        let r = clear(&bus, "SAM", false, &empty());
        assert_eq!(bus.logins(), 1);
        assert!(!r.ok);
        assert_eq!(
            r.message,
            "Signalerfassungs- und Ansteuermodul (SAM) nicht gelöscht. Keine Antwort vom \
             Steuergerät."
        );
        assert!(matches!(r.report.unwrap().state, EcuState::Ok));

        let mut bus = FakeBus::new(vec![("190208", vec![0xFF])]);
        bus.fails = vec![("14FFFFFF", ovms::OvmsResult::BusAsleep)];
        let r = clear(&bus, "NLG6", false, &empty());
        assert!(!r.ok);
        assert!(
            r.message.ends_with("Bus schläft. Zündung an?"),
            "{}",
            r.message
        );

        let mut bus = FakeBus::new(vec![("190208", vec![0xFF])]);
        bus.fails = vec![("14FFFFFF", ovms::OvmsResult::Nrc(0x22))];
        let r = clear(&bus, "NLG6", false, &empty());
        assert!(!r.ok);
        // Eine NRC ist eine Antwort: Gesendet wurde also (xse canwrite steht). Kein Hinweis
        // auf CAN-Write, der mit dem Schalter der App verwechselt wuerde.
        assert!(
            r.message
                .ends_with("Das Steuergerät lehnt das Löschen ab (NRC 0x22). Zündung an?"),
            "{}",
            r.message
        );
        assert!(!r.message.contains("CAN-Write"), "{}", r.message);

        // KWP: die Diagnosesession (1092) klappt, das Loeschen nicht. Es zaehlt die
        // Antwort auf den Loeschbefehl.
        let mut bus = FakeBus::new(vec![("1092", vec![]), ("1802FF00", vec![0x00])]);
        bus.fails = vec![("14FF00", ovms::OvmsResult::Nrc(0x22))];
        let r = clear(&bus, "Klima", false, &empty());
        assert!(!r.ok);
        assert!(r.message.contains("NRC 0x22"), "{}", r.message);
    }

    #[test]
    fn clear_real_session_klima_and_nlg6() {
        // Echte Loesch-Sitzung vom 26.09.: Klima 1092, 14FF00, 1081, 1802FF00; Ladegeraet
        // 14FFFFFF, 190208 (nur die Verfuegbarkeitsmaske 7B, also kein Fehler mehr).
        let r = clear(&TranscriptBus(SESSION_CLEAR), "Klima", false, &empty());
        assert!(r.ok);
        assert_eq!(r.message, "Klimaregelung gelöscht.");
        assert_eq!(r.befund.as_deref(), Some(BEFUND));
        assert!(matches!(r.report.unwrap().state, EcuState::Ok));
        let r = clear(&TranscriptBus(SESSION_CLEAR), "NLG6", false, &empty());
        assert!(r.ok);
        assert!(matches!(r.report.unwrap().state, EcuState::Ok));
    }

    #[test]
    fn clear_safety_module_without_confirmation_opens_no_session() {
        // Sicherheitsrelevante Module loescht das Backend nur mit confirm_safety, nicht nur
        // die Oberflaeche verlangt die zweite Rueckfrage.
        for needle in ["BMS", "CSHV", "ESP", "EPS"] {
            let bus = FakeBus::new(vec![
                ("1092", vec![]),
                ("14FF00", vec![0xFF, 0x00]),
                ("14FFFFFF", vec![]),
            ]);
            let r = clear(&bus, needle, false, &empty());
            assert!(!r.ok, "{needle}");
            assert_eq!(bus.logins(), 0, "{needle}: keine Sitzung");
            assert!(bus.calls().is_empty(), "{needle}: {:?}", bus.calls());
            assert!(r.message.contains("sicherheitsrelevant"), "{}", r.message);
            assert!(r.report.is_none(), "{needle}: Karte bleibt, wie sie ist");
        }
    }

    #[test]
    fn clear_safety_module_with_confirmation_clears() {
        let bus = FakeBus::new(vec![
            ("1092", vec![]),
            ("14FF00", vec![0xFF, 0x00]),
            ("1802FF00", vec![0x00]),
        ]);
        let r = clear(&bus, "ESP", true, &empty());
        assert!(r.ok, "{}", r.message);
        assert_eq!(bus.logins(), 1);
        assert_eq!(
            bus.calls(),
            [
                "v.p.speed",
                "784 1081",
                "784 1802FF00",
                "v.p.speed",
                "784 1092",
                "784 14FF00",
                "784 1081",
                "784 1802FF00"
            ]
        );
    }

    // Echte Antwort des Airbag-Moduls (sehr wahrscheinlich) vom 26.09.2026: kein Fehler.
    const AIRBAG_1802: &str = "7a4[7a5] 1802ff00: Response:\n00                                              | .               \n";

    #[test]
    fn clear_read_only_module_refused_without_session() {
        // Auch mit bestaetigter zweiter Rueckfrage: das Airbag-Modul bleibt nur lesend.
        let bus = FakeBus::new(vec![
            ("1092", vec![]),
            ("14FF00", vec![0xFF, 0x00]),
            ("1802FF00", vec![0x00]),
        ]);
        let r = clear(&bus, "Airbag", true, &empty());
        assert!(!r.ok);
        assert_eq!(bus.logins(), 0, "keine Sitzung");
        assert!(bus.calls().is_empty(), "{:?}", bus.calls());
        assert!(r.message.contains("nur gelesen"), "{}", r.message);
        assert!(r.report.is_none());
    }

    #[test]
    fn airbag_reads_like_other_kwp_modules_and_is_marked_read_only() {
        let r = read_all_with(&TranscriptBus(AIRBAG_1802), &[ecu("Airbag")]);
        assert!(matches!(r[0].state, EcuState::Ok));
        assert_eq!(r[0].address, "0x7A4 / 0x7A5");
        let v = serde_json::to_value(&r[0]).unwrap();
        assert_eq!(v["read_only"], true);
        assert_eq!(v["safety"], false);
        assert!(v["hint"].as_str().unwrap_or("").contains("Zündung"));
        let bus = kwp_bus(&[0x00]);
        let _ = report(&bus, "Airbag");
        assert_eq!(bus.calls(), ["7A4 1081", "7A4 1802FF00"]);
        let klima = serde_json::to_value(report(&kwp_bus(&[0x00]), "Klima")).unwrap();
        assert_eq!(klima["read_only"], false);
    }

    #[test]
    fn report_says_which_modules_are_safety_relevant() {
        let esp = serde_json::to_value(report(&kwp_bus(&[0x00]), "ESP")).unwrap();
        assert_eq!(esp["safety"], true);
        let klima = serde_json::to_value(report(&kwp_bus(&[0x00]), "Klima")).unwrap();
        assert_eq!(klima["safety"], false);
    }

    #[test]
    fn clear_while_moving_or_speed_unreadable_clears_nothing() {
        // Die Geschwindigkeit steht am Anfang der Loeschsitzung. Faehrt das Auto, oder ist
        // sie nicht lesbar, geht nichts ans Modul, und es gibt keinen Befund.
        for (speed, want) in [
            (ovms::Standstill::Moving("12km/h".into()), "12km/h"),
            (ovms::Standstill::Unknown(String::new()), "nicht lesbar"),
            (
                ovms::Standstill::Unknown("Permission denied (password).".into()),
                "Permission denied",
            ),
        ] {
            let mut bus = FakeBus::new(vec![
                ("1092", vec![]),
                ("14FF00", vec![0xFF, 0x00]),
                ("1802FF00", vec![0x00]),
            ]);
            bus.speed = speed;
            let r = clear(&bus, "Klima", false, &empty());
            assert!(!r.ok, "{want}");
            assert_eq!(bus.logins(), 1, "{want}");
            assert_eq!(bus.calls(), ["v.p.speed"], "{want}");
            assert!(
                r.message.starts_with("Nur am stehenden Fahrzeug"),
                "{}",
                r.message
            );
            assert!(r.message.contains(want), "{}", r.message);
            assert!(r.message.ends_with("Nichts gelöscht."), "{}", r.message);
            assert!(r.report.is_none(), "{want}");
            assert!(r.befund.is_none(), "{want}: nichts gelesen, kein Befund");
        }
    }

    #[test]
    fn clear_unknown_module_opens_no_session() {
        let bus = FakeBus::new(vec![]);
        let r = clear_named(
            &bus,
            "Gibt es nicht",
            true,
            &empty(),
            Ok(scratch("unbekannt")),
            &clock,
        );
        assert!(!r.ok);
        assert_eq!(r.message, "Unbekanntes Steuergerät: Gibt es nicht");
        assert!(r.report.is_none());
        assert!(bus.calls().is_empty());
    }

    #[test]
    fn report_keeps_the_raw_fault_answer() {
        let r = report(&rdks_bus(vec![]), "RDKS");
        assert_eq!(
            r.raw.as_deref(),
            Some("04 A2 79 20 D1 31 20 D1 65 20 D1 64 20")
        );
        assert_eq!(
            serde_json::to_value(&r).unwrap()["raw"],
            r.raw.clone().unwrap()
        );
        assert_eq!(report(&FakeBus::new(vec![]), "SAM").raw, None);
    }

    #[test]
    fn befund_has_codes_texts_status_and_the_times_the_card_shows() {
        // Karte wie in der Oberflaeche: RDKS mit vier Fehlern, fuer D164 Zeitangaben gelesen.
        let fresh = report(&rdks_bus(vec![]), "RDKS");
        let mut v = serde_json::to_value(&fresh).unwrap();
        v["faults"][3]["times"] = serde_json::to_value(Times::Stored(TimeInfo {
            sensor_id: Some("05CE89B".into()),
            wheel: Some("hinten links".into()),
            ..info(79328, 80432, 19, 10)
        }))
        .unwrap();
        v["times_note"] = serde_json::Value::Null;
        let card: CardIn = serde_json::from_value(v).unwrap();
        let raw = fresh.raw.as_deref().unwrap();
        let b = serde_json::to_value(befund_for(&ecu("RDKS"), raw, &fresh.sensor_ids, &card, NOW))
            .unwrap();
        assert_eq!(b["zeit_utc"], "2026-09-26T08:39:14Z");
        assert_eq!(b["geraet"], "Reifendruckkontrolle (RDKS)");
        assert_eq!(b["adressen"], "0x6B8 / 0x4F8");
        assert_eq!(b["protokoll"], "KWP2000");
        assert_eq!(b["rohantwort"], "04 A2 79 20 D1 31 20 D1 65 20 D1 64 20");
        assert_eq!(b["sensor_ids"][0], "05CB38E");
        let f = b["fehler"].as_array().expect("Fehlerliste");
        let codes: Vec<&str> = f.iter().map(|x| x["code"].as_str().unwrap()).collect();
        assert_eq!(codes, ["B2279", "U1131", "U1165", "U1164"]);
        assert_eq!(f[3]["daimler"], "D164");
        assert!(f[3]["klartext"].as_str().unwrap().contains("hinten links"));
        assert_eq!(f[3]["status"], "gespeichert, aktuell nicht vorhanden");
        assert_eq!(f[3]["status_roh"], "20");
        assert_eq!(f[3]["zeitangaben"]["kind"], "Stored");
        assert_eq!(f[3]["zeitangaben"]["value"]["first_km"], 79328);
        assert!(f[0]["zeitangaben"].is_null(), "nicht gelesen");
        assert_eq!(f[0]["klartext"], UNKNOWN_TEXT);
        // Gelesen in der Loeschsitzung selbst; ob geloescht wurde, weiss die Datei nicht.
        let note = b["hinweis"].as_str().unwrap_or_default();
        assert!(
            note.starts_with("Gelesen in der Löschsitzung, unmittelbar vor dem Löschversuch."),
            "{note}"
        );
    }

    #[test]
    fn befund_uds_status_in_words() {
        let fresh = report(&nlg6_bus(vec![]), "NLG6");
        let card = card_of(&fresh);
        let raw = fresh.raw.as_deref().unwrap();
        let b = serde_json::to_value(befund_for(&ecu("NLG6"), raw, &[], &card, 0)).unwrap();
        assert_eq!(b["protokoll"], "UDS");
        let f = &b["fehler"][0];
        assert_eq!(f["code"], "P0D28-FB");
        assert_eq!(f["rohbytes"], "0D28FB");
        assert_eq!(f["status_roh"], "28");
        assert_eq!(f["status"], "bestätigt, seit dem Löschen fehlgeschlagen");
        assert!(f["daimler"].is_null());
        assert!(b.get("sensor_ids").is_none(), "nur beim RDKS");
    }

    /// Klima mit B1088 (01 90 88 20) beim Lesen, nach dem Loeschen leer.
    fn klima_b1088() -> FakeBus {
        let mut bus = FakeBus::new(vec![
            ("1092", vec![]),
            ("14FF00", vec![0xFF, 0x00]),
            ("1081", vec![]),
            ("1802FF00", vec![0x01, 0x90, 0x88, 0x20]),
        ]);
        bus.after = vec![("1802FF00", vec![0x00])];
        bus
    }

    #[test]
    fn befund_holds_the_fresh_read_and_is_saved_before_clearing() {
        // Die Loeschsitzung liest den Fehlerspeicher nach der Stillstandspruefung neu. Der
        // Befund zeigt genau diese Antwort und die Zeit des Lesens, gespeichert wird er,
        // bevor 1092 und der Loeschbefehl rausgehen.
        let bus = klima_b1088();
        let card = card_of(&report(&klima_b1088(), "Klima"));
        let mut kept: Vec<serde_json::Value> = Vec::new();
        let r = clear_with(
            &bus,
            &ecu("Klima"),
            false,
            &card,
            &clock,
            &mut |_: &data::Ecu, b: &Befund| {
                bus.calls.borrow_mut().push("befund".into());
                kept.push(serde_json::to_value(b).unwrap());
                saved(&ecu("Klima"), b)
            },
        );
        assert_eq!(
            bus.calls(),
            [
                "v.p.speed",
                "7A2 1081",
                "7A2 1802FF00",
                "v.p.speed",
                "befund",
                "7A2 1092",
                "7A2 14FF00",
                "7A2 1081",
                "7A2 1802FF00"
            ]
        );
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0]["rohantwort"], "01 90 88 20");
        assert_eq!(kept[0]["fehler"][0]["code"], "B1088");
        assert_eq!(kept[0]["zeit_utc"], "2026-09-26T08:39:14Z");
        assert!(r.ok, "{}", r.message);
        assert_eq!(r.message, "Klimaregelung gelöscht.");
        assert_eq!(r.befund.as_deref(), Some(BEFUND));
        assert!(matches!(r.report.unwrap().state, EcuState::Ok));
    }

    #[test]
    fn clear_refuses_entries_that_appeared_since_reading() {
        // SAM um 10:00 gelesen (B1720), um 11:00 geloescht: Inzwischen steht dort ein
        // weiterer Eintrag. Nichts wird geloescht, kein Befund, die Karte zeigt den neuen
        // Stand.
        let card = card_of(&report(&kwp_bus(&[0x01, 0x97, 0x20, 0x20]), "SAM"));
        let mut bus = kwp_bus(&[0x02, 0x97, 0x20, 0x20, 0x90, 0x88, 0x20]);
        bus.data.push(("14FF00", vec![0xFF, 0x00]));
        bus.data.push(("1092", vec![]));
        let mut stored = false;
        let r = clear_with(
            &bus,
            &ecu("SAM"),
            false,
            &card,
            &clock,
            &mut |_: &data::Ecu, _: &Befund| {
                stored = true;
                Ok(BEFUND.to_string())
            },
        );
        assert!(!r.ok);
        assert!(!stored, "kein Befund");
        assert_eq!(bus.logins(), 1);
        assert!(
            !bus.calls()
                .iter()
                .any(|c| c.ends_with("14FF00") || c.ends_with("1092")),
            "{:?}",
            bus.calls()
        );
        assert!(r.message.contains("B1088"), "{}", r.message);
        assert!(r.message.contains("Nichts gelöscht"), "{}", r.message);
        assert!(r.befund.is_none());
        let shown = r.report.expect("neuer Stand");
        assert_eq!(shown.faults.len(), 2);
    }

    #[test]
    fn clear_with_an_empty_card_deletes_nothing_it_did_not_show() {
        // Direkt aufgerufen ohne Fehler auf der Karte: Was im Modul steht, hat niemand
        // gesehen, also wird es nicht geloescht.
        let bus = klima_b1088();
        let r = clear(&bus, "Klima", false, &empty());
        assert!(!r.ok);
        assert!(r.message.contains("B1088"), "{}", r.message);
        assert!(
            !bus.calls().iter().any(|c| c.ends_with("14FF00")),
            "{:?}",
            bus.calls()
        );
    }

    #[test]
    fn clear_without_a_fresh_fault_list_clears_nothing() {
        // Das Modul antwortet in der Loeschsitzung nicht mehr (Zuendung aus): kein Befund
        // aus alten Daten, kein Loeschen. Die Karte bleibt, wie sie ist.
        let card = card_of(&report(&klima_b1088(), "Klima"));
        let bus = FakeBus::new(vec![("14FF00", vec![0xFF, 0x00])]);
        let mut stored = false;
        let r = clear_with(
            &bus,
            &ecu("Klima"),
            false,
            &card,
            &clock,
            &mut |_: &data::Ecu, _: &Befund| {
                stored = true;
                Ok(BEFUND.to_string())
            },
        );
        assert!(!r.ok && !stored);
        assert_eq!(
            r.message,
            "Klimaregelung: Fehlerspeicher nicht gelesen (keine Antwort). Nichts gelöscht."
        );
        assert!(
            !bus.calls().iter().any(|c| c.ends_with("14FF00")),
            "{:?}",
            bus.calls()
        );
        assert!(r.report.is_none() && r.befund.is_none());
    }

    #[test]
    fn clear_goes_ahead_when_entries_vanished_since_reading() {
        // Weniger als beim Auslesen: geloescht wird, der Befund zeigt den Stand von jetzt.
        let card = card_of(&report(
            &kwp_bus(&[0x02, 0x97, 0x20, 0x20, 0x90, 0x88, 0x20]),
            "SAM",
        ));
        let mut bus = kwp_bus(&[0x01, 0x90, 0x88, 0x20]);
        bus.data.push(("14FF00", vec![0xFF, 0x00]));
        bus.data.push(("1092", vec![]));
        let mut kept = Vec::new();
        let r = clear_with(
            &bus,
            &ecu("SAM"),
            false,
            &card,
            &clock,
            &mut |_: &data::Ecu, b: &Befund| {
                kept.push(serde_json::to_value(b).unwrap());
                Ok(BEFUND.to_string())
            },
        );
        assert!(r.ok, "{}", r.message);
        assert_eq!(kept[0]["rohantwort"], "01 90 88 20");
        assert!(
            bus.calls().iter().any(|c| c == "7A0 14FF00"),
            "{:?}",
            bus.calls()
        );
    }

    #[test]
    fn without_befund_nothing_is_cleared() {
        let bus = klima_b1088();
        let card = card_of(&report(&klima_b1088(), "Klima"));
        let r = clear_with(
            &bus,
            &ecu("Klima"),
            false,
            &card,
            &clock,
            &mut |_: &data::Ecu, _: &Befund| {
                Err("Ordner befunde nicht anlegbar: Permission denied".into())
            },
        );
        assert!(!r.ok);
        assert_eq!(bus.logins(), 1);
        assert_eq!(
            bus.calls(),
            ["v.p.speed", "7A2 1081", "7A2 1802FF00", "v.p.speed"],
            "gelesen, aber nichts gesendet"
        );
        assert_eq!(
            r.message,
            "Befund nicht gespeichert (Ordner befunde nicht anlegbar: Permission denied). \
             Nichts gelöscht: Ohne Befund löscht die App nicht."
        );
        assert!(r.report.is_none() && r.befund.is_none());
    }

    #[test]
    fn refused_modules_write_no_befund() {
        for (needle, confirm) in [("Airbag", true), ("ESP", false)] {
            let bus = FakeBus::new(vec![]);
            let mut called = false;
            let r = clear_with(
                &bus,
                &ecu(needle),
                confirm,
                &empty(),
                &clock,
                &mut |_: &data::Ecu, _: &Befund| {
                    called = true;
                    Ok(BEFUND.to_string())
                },
            );
            assert!(!r.ok && !called, "{needle}");
            assert!(r.befund.is_none());
        }
    }

    #[test]
    fn standstill_refusal_saves_no_befund() {
        // Nichts gelesen, nichts gesichert: die Meldung nennt keinen Befund.
        let mut bus = FakeBus::new(vec![]);
        bus.speed = ovms::Standstill::Moving("12km/h".into());
        let r = clear(&bus, "Klima", false, &empty());
        assert_eq!(
            r.message,
            "Nur am stehenden Fahrzeug: Das OVMS meldet 12km/h. Nichts gelöscht."
        );
        assert!(r.befund.is_none());
    }

    #[test]
    fn clear_named_writes_the_befund_file_into_the_folder() {
        let dir = scratch("datei").join("befunde");
        let card = card_of(&report(&klima_b1088(), "Klima"));
        let r = clear_named(
            &klima_b1088(),
            "Klimaregelung",
            false,
            &card,
            Ok(dir.clone()),
            &clock,
        );
        assert!(r.ok, "{}", r.message);
        let path = r.befund.expect("Pfad");
        assert_eq!(
            std::path::Path::new(&path),
            dir.join("2026-09-26_08-39-14_Klimaregelung.json")
        );
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["fehler"][0]["code"], "B1088");
        assert_eq!(v["rohantwort"], "01 90 88 20");
        assert_eq!(v["geraet"], "Klimaregelung");
        // Kein App-Datenverzeichnis: kein Befund, kein Loeschen.
        let bus = klima_b1088();
        let r = clear_named(
            &bus,
            "Klimaregelung",
            false,
            &card,
            Err("kein Ordner".into()),
            &clock,
        );
        assert!(!r.ok);
        assert!(r.message.contains("kein Ordner"), "{}", r.message);
        assert!(
            !bus.calls().iter().any(|c| c.ends_with("14FF00")),
            "{:?}",
            bus.calls()
        );
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }
    /// Karte zum Loeschen mit Namen, wie "Alle Fehler löschen" sie schickt.
    fn named(r: &EcuReport) -> CardIn {
        card_of(r)
    }

    /// Ladegeraet mit P0D28-FB und Klima mit B1088; nach dem Loeschen beide leer.
    fn nlg6_and_klima() -> FakeBus {
        let mut bus = FakeBus::new(vec![
            ("61A 190208", vec![0xFF, 0x0D, 0x28, 0xFB, 0x28]),
            ("7A2 1802FF00", vec![0x01, 0x90, 0x88, 0x20]),
            ("1092", vec![]),
            ("14FF00", vec![0xFF, 0x00]),
            ("14FFFFFF", vec![]),
        ]);
        bus.after = vec![("61A 190208", vec![0xFF]), ("7A2 1802FF00", vec![0x00])];
        bus
    }

    fn clear_all_test(bus: &impl Bus, cards: &[CardIn]) -> ClearAllOut {
        clear_all_with(bus, cards, &clock, &mut saved)
    }

    #[test]
    fn clear_all_clears_every_module_in_one_session() {
        // Frueher je Modul eine eigene Anmeldung, direkt hintereinander (das Muster, das
        // das OVMS am 26.09. abstuerzen liess). Jetzt EINE Sitzung: Stillstand, alles lesen,
        // Stillstand, dann je Modul loeschen und nachlesen.
        let cards = [
            named(&report(&nlg6_and_klima(), "NLG6")),
            named(&report(&nlg6_and_klima(), "Klima")),
        ];
        let bus = nlg6_and_klima();
        let out = clear_all_test(&bus, &cards);
        assert_eq!(bus.logins(), 1, "eine Sitzung fuer alle Module");
        assert_eq!(
            bus.calls(),
            [
                "v.p.speed",
                "61A 190208",
                "7A2 1081",
                "7A2 1802FF00",
                "v.p.speed",
                "61A 14FFFFFF",
                "61A 190208",
                "7A2 1092",
                "7A2 14FF00",
                "7A2 1081",
                "7A2 1802FF00"
            ]
        );
        assert!(out.error.is_none());
        let names: Vec<&str> = out.results.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, [ecu("NLG6").name.as_str(), "Klimaregelung"]);
        assert!(
            out.results.iter().all(|r| r.ok),
            "{:?}",
            out.results.iter().map(|r| &r.message).collect::<Vec<_>>()
        );
        assert!(out
            .results
            .iter()
            .all(|r| r.befund.as_deref() == Some(BEFUND)));
        assert!(out
            .results
            .iter()
            .all(|r| matches!(r.report.as_ref().map(|x| &x.state), Some(EcuState::Ok))));
    }

    #[test]
    fn clear_all_refuses_safety_read_only_and_unknown_modules_itself() {
        let esp = named(&report(&kwp_bus(&[0x01, 0x55, 0x02, 0x30]), "ESP"));
        let airbag = named(&report(&kwp_bus(&[0x01, 0x55, 0x02, 0x30]), "Airbag"));
        let unknown = CardIn {
            name: "Gibt es nicht".into(),
            ..CardIn::default()
        };
        let klima = named(&report(&nlg6_and_klima(), "Klima"));
        let bus = nlg6_and_klima();
        let out = clear_all_test(&bus, &[esp, airbag, unknown, klima]);
        assert_eq!(bus.logins(), 1);
        assert!(
            bus.calls()
                .iter()
                .all(|c| c == "v.p.speed" || c.starts_with("7A2 ")),
            "nur die Klima geht ans OVMS: {:?}",
            bus.calls()
        );
        assert_eq!(out.results.len(), 4);
        assert!(
            out.results[0].message.contains("sicherheitsrelevant"),
            "{}",
            out.results[0].message
        );
        assert!(
            out.results[1].message.contains("nur gelesen"),
            "{}",
            out.results[1].message
        );
        assert!(
            out.results[2].message.contains("Unbekanntes Steuergerät"),
            "{}",
            out.results[2].message
        );
        assert!(out.results[..3]
            .iter()
            .all(|r| !r.ok && r.report.is_none() && r.befund.is_none()));
        assert!(out.results[3].ok, "{}", out.results[3].message);
        // Nur Abgelehntes: gar keine Sitzung.
        let bus = nlg6_and_klima();
        let out = clear_all_test(&bus, &[named(&report(&kwp_bus(&[0x00]), "ESP"))]);
        assert_eq!(bus.logins(), 0);
        assert!(!out.results[0].ok);
    }

    #[test]
    fn clear_all_not_standing_clears_nothing_and_names_no_befund() {
        let cards = [
            named(&report(&nlg6_and_klima(), "NLG6")),
            named(&report(&nlg6_and_klima(), "Klima")),
        ];
        let mut bus = nlg6_and_klima();
        bus.speed = ovms::Standstill::Moving("12km/h".into());
        let out = clear_all_test(&bus, &cards);
        assert_eq!(bus.logins(), 1);
        assert_eq!(bus.calls(), ["v.p.speed"]);
        assert_eq!(
            out.error.as_deref(),
            Some("Nur am stehenden Fahrzeug: Das OVMS meldet 12km/h. Nichts gelöscht.")
        );
        assert!(out.results.is_empty());
    }

    #[test]
    fn clear_all_skips_only_the_module_with_new_entries() {
        let sam_card = named(&report(&kwp_bus(&[0x01, 0x97, 0x20, 0x20]), "SAM"));
        let klima = named(&report(&nlg6_and_klima(), "Klima"));
        let mut bus = nlg6_and_klima();
        // Das SAM hat inzwischen einen zweiten Eintrag.
        bus.data.push((
            "7A0 1802FF00",
            vec![0x02, 0x97, 0x20, 0x20, 0x90, 0x88, 0x20],
        ));
        let out = clear_all_test(&bus, &[sam_card, klima]);
        assert_eq!(bus.logins(), 1);
        assert!(
            !bus.calls()
                .iter()
                .any(|c| c == "7A0 14FF00" || c == "7A0 1092"),
            "{:?}",
            bus.calls()
        );
        assert!(
            bus.calls().iter().any(|c| c == "7A2 14FF00"),
            "{:?}",
            bus.calls()
        );
        assert!(!out.results[0].ok);
        assert!(out.results[0].befund.is_none());
        assert_eq!(
            out.results[0].report.as_ref().map(|r| r.faults.len()),
            Some(2)
        );
        assert!(out.results[1].ok);
    }

    #[test]
    fn clear_all_without_befund_clears_nothing() {
        let cards = [
            named(&report(&nlg6_and_klima(), "NLG6")),
            named(&report(&nlg6_and_klima(), "Klima")),
        ];
        let bus = nlg6_and_klima();
        let mut n = 0;
        let out = clear_all_with(&bus, &cards, &clock, &mut |_: &data::Ecu, _: &Befund| {
            n += 1;
            if n == 2 {
                Err("Platte voll".into())
            } else {
                Ok(BEFUND.to_string())
            }
        });
        assert!(
            !bus.calls().iter().any(|c| c.contains(" 14")),
            "{:?}",
            bus.calls()
        );
        assert!(out.error.as_deref().unwrap_or("").contains("Platte voll"));
        assert!(out.results.is_empty());
    }

    #[test]
    fn clear_all_json_matches_frontend_contract() {
        let cards = [named(&report(&nlg6_and_klima(), "Klima"))];
        let v = serde_json::to_value(clear_all_test(&nlg6_and_klima(), &cards)).unwrap();
        assert!(v["error"].is_null());
        let r = &v["results"][0];
        assert_eq!(r["name"], "Klimaregelung");
        assert_eq!(r["ok"], true);
        assert_eq!(r["message"], "Klimaregelung gelöscht.");
        assert_eq!(r["befund"], BEFUND);
        assert_eq!(r["report"]["state"]["kind"], "Ok");
        assert!(r.get("stop").is_none());
        // Die Karte kommt mit ihrem Namen (EcuReport-JSON).
        assert_eq!(cards[0].name, "Klimaregelung");
    }

    /// Fahrzeugstatus, den die Attrappe meldet: Werte der echten Sitzung vom 23.10.2026
    /// (Auto schlief, Kilometerstand als Platzhalter).
    fn status_asleep() -> status::StatusReport {
        status::StatusReport {
            reachable: true,
            error: None,
            soc: Some(100.0),
            real_soc: Some(98.3),
            soh: Some(95.1175),
            odometer_km: Some(12345.0),
            live: Some(false),
        }
    }

    #[test]
    fn test_connection_reads_the_status_session_without_can() {
        // Frueher ging 3E00 an das BMS; jetzt genau eine Status-Sitzung und keine einzige
        // obdii-Anfrage, auch keine Loeschsitzung und keine Zeitabfrage.
        let bus = FakeBus::new(vec![("3E00", vec![0x7E]), ("7E7 3E00", vec![0x7E])]);
        let r = connection_status(&bus);
        assert_eq!(bus.logins(), 1, "nur EINE Sitzung");
        assert_eq!(bus.calls(), ["status"]);
        assert_eq!(r, status_asleep());
    }
    #[test]
    fn status_session_commands_only_read_metrics() {
        // Befehlsliste der Sitzung, die test_connection und vehicle_status lesen.
        assert_eq!(
            ovms::STATUS_COMMANDS,
            [
                "metrics list v.b.soc",
                "metrics list xse.v.b.real.soc",
                "metrics list v.b.soh",
                "metrics list v.p.odometer",
                "metrics list v.e.on",
                "metrics list v.c.charging",
            ]
        );
        for c in ovms::STATUS_COMMANDS {
            let lower = c.to_lowercase();
            assert!(lower.starts_with("metrics list "), "{c}");
            for bad in ["obdii", "can1", "3e00", "request", "re list", "vfs"] {
                assert!(!lower.contains(bad), "{c}: {bad}");
            }
        }
    }
    #[test]
    fn status_json_for_connection_bar_and_settings() {
        // Was die Oberflaeche von test_connection und vehicle_status bekommt.
        let v = serde_json::to_value(status_asleep()).unwrap();
        assert_eq!(v["reachable"], true);
        assert!(v["error"].is_null());
        assert_eq!(v["odometer_km"], 12345.0);
        assert_eq!(v["live"], false);
        let down = status::StatusReport::unreachable(status::ConnError::new(
            status::ConnErrorKind::NameNotResolved,
            "ssh: Could not resolve hostname ovms.local: Name or service not known",
        ));
        let v = serde_json::to_value(down).unwrap();
        assert_eq!(v["reachable"], false);
        assert_eq!(v["error"]["kind"], "NameNotResolved");
        assert!(v["soc"].is_null() && v["live"].is_null());
    }
}
