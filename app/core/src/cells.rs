//! Zellwerte des Hochvoltakkus aus den Metriken des OVMS (Sitzung in ovms.rs, cells_with):
//! Spannung, Temperatur und Kapazitaet je Zelle und die Kennzahlen des Packs.
//! Bedeutung der Metriken laut Quelltext der Firmware (vehicle_smarted/src/ed_can_poll.cpp,
//! vehicle/vehicle_bms.cpp).

/// Zellspannungen in V, Komma-getrennt, Einheit am Ende der Liste.
const CELL_VOLTAGE: &str = "v.b.c.voltage";
/// Tiefster und hoechster Wert je Zelle seit dem letzten Zuruecksetzen der Statistik.
const CELL_VOLTAGE_MIN: &str = "v.b.c.voltage.min";
const CELL_VOLTAGE_MAX: &str = "v.b.c.voltage.max";
/// Groesste Abweichung je Zelle vom Packmittel in V, mit Vorzeichen.
const CELL_VOLTAGE_DEV_MAX: &str = "v.b.c.voltage.dev.max";
/// Warnstufe je Zelle (0 ok, 1 Warnung, 2 Alarm), bleibt bis zum Zuruecksetzen stehen.
const CELL_VOLTAGE_ALERT: &str = "v.b.c.voltage.alert";
/// Temperaturfuehler in °C, mit min/max/Warnstufe wie die Spannungen.
const CELL_TEMP: &str = "v.b.c.temp";
const CELL_TEMP_MIN: &str = "v.b.c.temp.min";
const CELL_TEMP_MAX: &str = "v.b.c.temp.max";
const CELL_TEMP_ALERT: &str = "v.b.c.temp.alert";
/// Kapazitaet je Zelle als Rohwert in As/10 (ohne Einheit).
const CELL_CAPACITY: &str = "xse.v.b.c.capacity";
const CELL_CAPACITY_MIN: &str = "xse.v.b.c.capacity.min";

/// Metriken je Zelle oder Fuehler. Fehlen sie alle, hat das OVMS nicht (verwertbar)
/// geantwortet.
const CELL_METRICS: [&str; 11] = [
    CELL_VOLTAGE,
    CELL_VOLTAGE_MIN,
    CELL_VOLTAGE_MAX,
    CELL_VOLTAGE_DEV_MAX,
    CELL_VOLTAGE_ALERT,
    CELL_TEMP,
    CELL_TEMP_MIN,
    CELL_TEMP_MAX,
    CELL_TEMP_ALERT,
    CELL_CAPACITY,
    CELL_CAPACITY_MIN,
];

/// Rohwerte der Kapazitaet sind As/10: 1 Ah = 3600 As = 360 Rohschritte.
const RAW_PER_AH: f64 = 360.0;

/// Einheiten, wie `metrics list` sie anhaengt.
const VOLT: &str = "V";
const CELSIUS: &str = "°C";
const PERCENT: &str = "%";
const SECONDS: &str = "Sec";
const NO_UNIT: &str = "";

/// Eine Zelle des Packs, Reihenfolge wie im OVMS.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Cell {
    /// Zellnummer, 1-basiert (wie xse.v.b.p.*.min.cell).
    pub index: u16,
    /// Aktuelle Spannung in V.
    pub voltage: Option<f32>,
    /// Tiefste und hoechste Spannung seit dem letzten Zuruecksetzen der Statistik.
    pub voltage_min: Option<f32>,
    pub voltage_max: Option<f32>,
    /// Groesste Abweichung vom Packmittel in V, mit Vorzeichen.
    pub dev_max: Option<f32>,
    /// 0 ok, 1 Warnung, 2 Alarm (fehlend 0).
    pub alert: u8,
    /// Kapazitaet in Ah (xse.v.b.c.capacity / 360).
    pub capacity_ah: Option<f32>,
    /// Kleinste Kapazitaet seit dem Zuruecksetzen in Ah (xse.v.b.c.capacity.min / 360).
    pub capacity_min_ah: Option<f32>,
}

/// Ein Temperaturfuehler des Packs (Werte in °C).
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct TempSensor {
    /// Fuehlernummer, 1-basiert.
    pub index: u16,
    pub temp: Option<f32>,
    pub min: Option<f32>,
    pub max: Option<f32>,
    /// 0 ok, 1 Warnung, 2 Alarm (fehlend 0).
    pub alert: u8,
}

/// Kennzahlen des Packs. Spannungen in V, Temperaturen in °C, Anteile in %.
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq)]
pub struct PackStats {
    /// Anzeige-SOC (v.b.soc).
    pub soc: Option<f32>,
    /// Echter SOC (xse.v.b.real.soc).
    pub real_soc: Option<f32>,
    /// Vom OVMS berechnet: Kapazitaet der schwaechsten Zelle in Ah / 52 Ah.
    pub soh: Option<f32>,
    /// Packspannung (v.b.voltage).
    pub hv_voltage: Option<f32>,
    pub voltage_avg: Option<f32>,
    pub voltage_min: Option<f32>,
    pub voltage_max: Option<f32>,
    pub voltage_stddev: Option<f32>,
    pub voltage_stddev_max: Option<f32>,
    /// Zellnummern (1-basiert) der tiefsten und hoechsten Spannung.
    pub voltage_min_cell: Option<u16>,
    pub voltage_max_cell: Option<u16>,
    pub temp_avg: Option<f32>,
    pub temp_min: Option<f32>,
    pub temp_max: Option<f32>,
    /// Mittlere Zellkapazitaet in Ah (xse.v.b.p.capacity.avg / 360).
    pub capacity_avg_ah: Option<f32>,
    /// Zellnummern (1-basiert) der kleinsten und groessten Kapazitaet.
    pub capacity_min_cell: Option<u16>,
    pub capacity_max_cell: Option<u16>,
    /// Guete der letzten Kapazitaetsmessung des BMS (0 bis 1).
    pub capacity_quality: Option<f32>,
    /// Tage seit der letzten Kapazitaetsmessung des BMS.
    pub last_meas_days: Option<u32>,
}

/// Karte "Hochvoltakku": alle Zellen, Temperaturfuehler und Kennzahlen.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct CellReport {
    /// false: keine Sitzung oder keine einzige Zellmetrik in der Antwort.
    pub available: bool,
    /// true: Auto wach (Zuendung, Laden oder HV aktiv), die Werte sind aktuell.
    /// false: alle lesbaren Schalter "no", die Werte sind der letzte bekannte Stand.
    /// None: keiner der Schalter lesbar.
    pub live: Option<bool>,
    /// Reihenfolge wie im OVMS, Laenge = Zahl der Eintraege in v.b.c.voltage.
    pub cells: Vec<Cell>,
    /// Laenge = Zahl der Eintraege in v.b.c.temp.
    pub temps: Vec<TempSensor>,
    pub pack: PackStats,
    /// Sekunden seit dem Start des OVMS (m.monotonic): laengstmoegliche Spanne der
    /// min/max-Werte, ein manuelles Zuruecksetzen ist daran nicht erkennbar.
    pub stats_since_secs: Option<u64>,
}

impl CellReport {
    /// Keine Antwort vom OVMS.
    pub fn unavailable() -> Self {
        CellReport {
            available: false,
            live: None,
            cells: Vec::new(),
            temps: Vec::new(),
            pack: PackStats::default(),
            stats_since_secs: None,
        }
    }
}

/// Zahl aus einem Metrikwert, die erwartete Einheit am Ende darf fehlen. Text, eine
/// andere Einheit (etwa °F bei anderer Benutzereinstellung) und nicht endliche Werte
/// ergeben None. Auch fuer den Fahrzeugstatus (status.rs).
pub(crate) fn number(val: &str, unit: &str) -> Option<f64> {
    let t = val.trim();
    t.strip_suffix(unit)
        .unwrap_or(t)
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

/// Komma-getrennte Liste ("4.135,4.114,4.112V"), die Einheit steht am Ende. Leere oder
/// fehlende Metrik: leere Liste. Nicht zahlenartige Eintraege werden None und behalten
/// ihre Position. Steht eine andere Einheit am Ende ("60.4°F"), gilt sie fuer die ganze
/// Liste: dann ist kein Eintrag ein Wert, die Zahl der Eintraege bleibt.
fn number_list(val: Option<&str>, unit: &str) -> Vec<Option<f64>> {
    let v = match val.map(str::trim) {
        None | Some("") => return Vec::new(),
        Some(v) => v,
    };
    let body = v.strip_suffix(unit).unwrap_or(v);
    let last = body.rsplit(',').next().unwrap_or("").trim();
    let suffix = last.trim_start_matches(|c: char| c.is_ascii_digit() || ".+-eE".contains(c));
    let foreign_unit = !suffix.is_empty() && suffix.len() < last.len();
    body.split(',')
        .map(|p| number(p, unit).filter(|_| !foreign_unit))
        .collect()
}

/// Eintrag `i` einer Liste als f32; fehlende Indizes (kuerzere Liste) ergeben None.
fn at(list: &[Option<f64>], i: usize) -> Option<f32> {
    list.get(i).copied().flatten().map(|v| v as f32)
}

/// Warnstufe aus einem Listeneintrag: 1 Warnung, ab 2 Alarm, alles andere 0.
fn alert_at(list: &[Option<f64>], i: usize) -> u8 {
    match list.get(i).copied().flatten() {
        Some(v) if v >= 2.0 => 2,
        Some(v) if v >= 1.0 => 1,
        _ => 0,
    }
}

/// Kapazitaets-Rohwert (As/10) in Ah.
fn ah(raw: f64) -> f32 {
    (raw / RAW_PER_AH) as f32
}

/// Ganze Zahl ab 0 (Zaehler, Tage, Zellnummern), sonst None.
fn whole(val: Option<&str>, unit: &str) -> Option<u64> {
    let v = number(val?, unit)?;
    (v >= 0.0 && v.fract() == 0.0 && v <= u64::MAX as f64).then_some(v as u64)
}

/// Zellnummer, 1-basiert. 0 (vom OVMS gesetzt, solange es keine Messung gibt) und
/// Nummern jenseits der Liste ergeben None.
fn cell_number(val: Option<&str>, count: usize) -> Option<u16> {
    whole(val, NO_UNIT)
        .filter(|n| (1..=count as u64).contains(n))
        .and_then(|n| u16::try_from(n).ok())
}

/// Schalter-Metrik ("yes" oder "no"), sonst None.
pub(crate) fn yes_no(val: Option<&str>) -> Option<bool> {
    match val?.trim() {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

/// Frische der Werte: Das OVMS fragt das BMS nur bei wachem Auto ab. Wach ist es, wenn
/// einer der Schalter (Zuendung, Laden, HV aktiv) "yes" ist; sind die lesbaren alle
/// "no", sind die Werte der letzte bekannte Stand; ohne lesbaren Schalter unbekannt.
/// Der Fahrzeugstatus (status.rs) liest nur Zuendung und Laden.
pub(crate) fn freshness(switches: &[Option<bool>]) -> Option<bool> {
    if switches.contains(&Some(true)) {
        Some(true)
    } else if switches.contains(&Some(false)) {
        Some(false)
    } else {
        None
    }
}

/// Karte "Hochvoltakku" aus den Metriken einer Sitzung. `metric` liefert den Wert einer
/// Metrik nach Namen (Some("") ohne Wert, None ohne Zeile). Nur bekannte Metriken werden
/// gelesen, und nur als Zahl oder Schalter: kein Text der Ausgabe gelangt ins Ergebnis.
pub fn cell_report<'a, F>(metric: F) -> CellReport
where
    F: Fn(&str) -> Option<&'a str>,
{
    if CELL_METRICS.iter().all(|m| metric(m).is_none()) {
        return CellReport::unavailable();
    }
    let list = |name: &str, unit: &str| number_list(metric(name), unit);
    let num = |name: &str, unit: &str| metric(name).and_then(|v| number(v, unit));
    let f = |name: &str, unit: &str| num(name, unit).map(|v| v as f32);

    let voltage = list(CELL_VOLTAGE, VOLT);
    let voltage_min = list(CELL_VOLTAGE_MIN, VOLT);
    let voltage_max = list(CELL_VOLTAGE_MAX, VOLT);
    let dev_max = list(CELL_VOLTAGE_DEV_MAX, VOLT);
    let voltage_alert = list(CELL_VOLTAGE_ALERT, NO_UNIT);
    let capacity = list(CELL_CAPACITY, NO_UNIT);
    let capacity_min = list(CELL_CAPACITY_MIN, NO_UNIT);
    let cells: Vec<Cell> = (0..voltage.len().min(usize::from(u16::MAX)))
        .map(|i| Cell {
            index: i as u16 + 1,
            voltage: at(&voltage, i),
            voltage_min: at(&voltage_min, i),
            voltage_max: at(&voltage_max, i),
            dev_max: at(&dev_max, i),
            alert: alert_at(&voltage_alert, i),
            capacity_ah: capacity.get(i).copied().flatten().map(ah),
            capacity_min_ah: capacity_min.get(i).copied().flatten().map(ah),
        })
        .collect();

    let temp = list(CELL_TEMP, CELSIUS);
    let temp_min = list(CELL_TEMP_MIN, CELSIUS);
    let temp_max = list(CELL_TEMP_MAX, CELSIUS);
    let temp_alert = list(CELL_TEMP_ALERT, NO_UNIT);
    let temps = (0..temp.len().min(usize::from(u16::MAX)))
        .map(|i| TempSensor {
            index: i as u16 + 1,
            temp: at(&temp, i),
            min: at(&temp_min, i),
            max: at(&temp_max, i),
            alert: alert_at(&temp_alert, i),
        })
        .collect();

    let count = cells.len();
    let pack = PackStats {
        soc: f("v.b.soc", PERCENT),
        real_soc: f("xse.v.b.real.soc", PERCENT),
        soh: f("v.b.soh", PERCENT),
        hv_voltage: f("v.b.voltage", VOLT),
        voltage_avg: f("v.b.p.voltage.avg", VOLT),
        voltage_min: f("v.b.p.voltage.min", VOLT),
        voltage_max: f("v.b.p.voltage.max", VOLT),
        voltage_stddev: f("v.b.p.voltage.stddev", VOLT),
        voltage_stddev_max: f("v.b.p.voltage.stddev.max", VOLT),
        voltage_min_cell: cell_number(metric("xse.v.b.p.voltage.min.cell"), count),
        voltage_max_cell: cell_number(metric("xse.v.b.p.voltage.max.cell"), count),
        temp_avg: f("v.b.p.temp.avg", CELSIUS),
        temp_min: f("v.b.p.temp.min", CELSIUS),
        temp_max: f("v.b.p.temp.max", CELSIUS),
        capacity_avg_ah: num("xse.v.b.p.capacity.avg", NO_UNIT).map(ah),
        capacity_min_cell: cell_number(metric("xse.v.b.p.capacity.min.cell"), count),
        capacity_max_cell: cell_number(metric("xse.v.b.p.capacity.max.cell"), count),
        capacity_quality: f("xse.v.b.p.capacity.quality", NO_UNIT),
        last_meas_days: whole(metric("xse.v.b.p.last.meas.days"), NO_UNIT)
            .and_then(|d| u32::try_from(d).ok()),
    };

    CellReport {
        available: true,
        live: freshness(&[
            yes_no(metric("v.e.on")),
            yes_no(metric("v.c.charging")),
            yes_no(metric("xse.v.b.hv.active")),
        ]),
        cells,
        temps,
        pack,
        stats_since_secs: whole(metric("m.monotonic"), SECONDS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Metrik-Nachschlag aus Paaren (Name, Wert), wie ihn ovms.rs aus einer Sitzung liefert.
    fn lookup<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<&'a str> {
        move |name| pairs.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
    }
    fn report(pairs: &[(&str, &str)]) -> CellReport {
        cell_report(lookup(pairs))
    }
    fn close(a: Option<f32>, b: f64) -> bool {
        a.is_some_and(|a| (f64::from(a) - b).abs() < 1e-4)
    }

    #[test]
    fn number_strips_the_expected_unit() {
        assert_eq!(number("4.135V", VOLT), Some(4.135));
        assert_eq!(number("15.67°C", CELSIUS), Some(15.67));
        assert_eq!(number("98.5%", PERCENT), Some(98.5));
        assert_eq!(number("2349908Sec", SECONDS), Some(2349908.0));
        // Einheit darf fehlen, Leerraum am Rand zaehlt nicht.
        assert_eq!(number(" 4.135 ", VOLT), Some(4.135));
        assert_eq!(number("18136", NO_UNIT), Some(18136.0));
        assert_eq!(number("-0.04313V", VOLT), Some(-0.04313));
    }
    #[test]
    fn number_rejects_text_and_foreign_units() {
        // Andere Einheit (Benutzereinstellung) waere ein falscher Wert: lieber keiner.
        assert_eq!(number("59.0°F", CELSIUS), None);
        assert_eq!(number("4135mV", VOLT), None);
        assert_eq!(number("50Ah", NO_UNIT), None);
        for t in ["", "yes", "abc", "NaN", "inf", "-", "4,1V"] {
            assert_eq!(number(t, VOLT), None, "{t:?}");
        }
    }
    #[test]
    fn number_list_unit_at_the_end_and_bad_entries_keep_position() {
        assert_eq!(
            number_list(Some("4.135,4.114,4.112V"), VOLT),
            [Some(4.135), Some(4.114), Some(4.112)]
        );
        assert_eq!(
            number_list(Some("4.1,,x,4.2V"), VOLT),
            [Some(4.1), None, None, Some(4.2)]
        );
        // Andere Einheit am Ende: die ganze Liste ist in dieser Einheit, also kein Wert.
        assert_eq!(number_list(Some("58.9,60.4°F"), CELSIUS), [None, None]);
        assert_eq!(number_list(Some("4135,4108mV"), VOLT), [None, None]);
        // Text als letzter Eintrag ist keine Einheit, Exponenten sind Zahlen.
        assert_eq!(
            number_list(Some("4.1,4.2,x"), VOLT),
            [Some(4.1), Some(4.2), None]
        );
        assert_eq!(
            number_list(Some("0.0132,-1e-05V"), VOLT),
            [Some(0.0132), Some(-1e-05)]
        );
        // Leere oder fehlende Metrik: keine Eintraege.
        assert!(number_list(Some(""), VOLT).is_empty());
        assert!(number_list(Some("   "), VOLT).is_empty());
        assert!(number_list(None, VOLT).is_empty());
    }
    #[test]
    fn whole_numbers_and_cell_numbers() {
        assert_eq!(whole(Some("2349908Sec"), SECONDS), Some(2349908));
        assert_eq!(whole(Some("6"), NO_UNIT), Some(6));
        assert_eq!(whole(Some("6.0"), NO_UNIT), Some(6));
        assert_eq!(whole(Some("6.5"), NO_UNIT), None);
        assert_eq!(whole(Some("-1"), NO_UNIT), None);
        assert_eq!(whole(Some(""), NO_UNIT), None);
        assert_eq!(whole(None, NO_UNIT), None);
        // 1-basiert; 0 heisst "noch nicht gemessen", jenseits der Liste gilt nicht.
        assert_eq!(cell_number(Some("63"), 93), Some(63));
        assert_eq!(cell_number(Some("1"), 93), Some(1));
        assert_eq!(cell_number(Some("93"), 93), Some(93));
        assert_eq!(cell_number(Some("0"), 93), None);
        assert_eq!(cell_number(Some("94"), 93), None);
        assert_eq!(cell_number(Some("63"), 0), None);
    }

    #[test]
    fn cells_are_one_based_with_all_values() {
        let r = report(&[
            ("v.b.c.voltage", "4.135,4.108V"),
            ("v.b.c.voltage.min", "3.455,3.405V"),
            ("v.b.c.voltage.max", "4.193,4.181V"),
            ("v.b.c.voltage.dev.max", "0.0132,-0.03343V"),
            ("v.b.c.voltage.alert", "0,1"),
            ("xse.v.b.c.capacity", "18000,17806"),
            ("xse.v.b.c.capacity.min", "16815,16317"),
        ]);
        assert!(r.available);
        assert_eq!(r.cells.len(), 2);
        let c = &r.cells[1];
        assert_eq!(c.index, 2);
        assert_eq!(c.voltage, Some(4.108));
        assert_eq!(c.voltage_min, Some(3.405));
        assert_eq!(c.voltage_max, Some(4.181));
        assert_eq!(c.dev_max, Some(-0.03343));
        assert_eq!(c.alert, 1);
        assert_eq!(r.cells[0].index, 1);
        assert_eq!(r.cells[0].alert, 0);
    }
    #[test]
    fn capacity_raw_as10_to_ah() {
        // Rohwert in As/10: Ah = Rohwert / 360.
        let r = report(&[
            ("v.b.c.voltage", "4.1,4.1V"),
            ("xse.v.b.c.capacity", "18000,17806"),
            ("xse.v.b.c.capacity.min", "16200,16179"),
            ("xse.v.b.p.capacity.avg", "18002.1"),
        ]);
        assert_eq!(r.cells[0].capacity_ah, Some(50.0));
        assert_eq!(r.cells[0].capacity_min_ah, Some(45.0));
        assert!(close(r.cells[1].capacity_ah, 17806.0 / 360.0));
        assert!(close(r.cells[1].capacity_min_ah, 16179.0 / 360.0));
        assert!(close(r.pack.capacity_avg_ah, 18002.1 / 360.0));
    }
    #[test]
    fn lists_of_different_length() {
        // Die Zahl der Zellen kommt aus v.b.c.voltage; kuerzere Listen lassen die
        // fehlenden Indizes leer, laengere zaehlen nicht mit.
        let r = report(&[
            ("v.b.c.voltage", "4.1,4.2,4.3V"),
            ("v.b.c.voltage.min", "3.4V"),
            ("v.b.c.voltage.alert", "0,2,0,1,1"),
            ("xse.v.b.c.capacity", "18000,18036"),
        ]);
        assert_eq!(r.cells.len(), 3);
        assert_eq!(r.cells[0].voltage_min, Some(3.4));
        assert_eq!(r.cells[1].voltage_min, None);
        assert_eq!(r.cells[2].voltage_min, None);
        let alerts: Vec<u8> = r.cells.iter().map(|c| c.alert).collect();
        assert_eq!(alerts, [0, 2, 0]);
        assert_eq!(r.cells[1].capacity_ah, Some(50.1));
        assert_eq!(r.cells[2].capacity_ah, None);
        // Fehlende Metriken je Zelle: None, Warnstufe 0.
        assert_eq!(r.cells[2].voltage_max, None);
        assert_eq!(r.cells[2].dev_max, None);
        assert_eq!(r.cells[2].capacity_min_ah, None);
    }
    #[test]
    fn alert_levels() {
        let r = report(&[
            ("v.b.c.voltage", "4,4,4,4,4,4V"),
            ("v.b.c.voltage.alert", "0,1,2,3,x,-1"),
        ]);
        let alerts: Vec<u8> = r.cells.iter().map(|c| c.alert).collect();
        assert_eq!(alerts, [0, 1, 2, 2, 0, 0]);
    }
    #[test]
    fn temperature_sensors() {
        let r = report(&[
            ("v.b.c.temp", "14.9688,15.7969,15.4375°C"),
            ("v.b.c.temp.min", "9.40625,9.57812,9.71875°C"),
            ("v.b.c.temp.max", "27.4688,29.2969°C"),
            ("v.b.c.temp.alert", "0,0,2"),
        ]);
        assert!(r.available);
        assert!(r.cells.is_empty());
        assert_eq!(r.temps.len(), 3);
        assert_eq!(
            r.temps[2],
            TempSensor {
                index: 3,
                temp: Some(15.4375),
                min: Some(9.71875),
                max: None,
                alert: 2
            }
        );
        assert_eq!(r.temps[0].index, 1);
        // Andere Temperatureinheit: keine Werte, die Fuehler bleiben gezaehlt.
        let r = report(&[("v.b.c.temp", "58.9,60.4°F")]);
        assert_eq!(r.temps.len(), 2);
        assert!(r.temps.iter().all(|t| t.temp.is_none()));
    }
    #[test]
    fn empty_metrics_mean_no_value() {
        // Metrik ohne Wert (z.B. nach Neustart des OVMS, bevor das BMS gefragt wurde): das
        // OVMS hat geantwortet, kennt aber keine Werte.
        let r = report(&[
            ("v.b.c.voltage", ""),
            ("v.b.c.temp", ""),
            ("xse.v.b.c.capacity", ""),
            ("v.b.soc", ""),
            ("v.b.soh", ""),
            ("xse.v.b.p.voltage.min.cell", ""),
            ("m.monotonic", ""),
            ("v.e.on", ""),
        ]);
        assert!(r.available);
        assert!(r.cells.is_empty());
        assert!(r.temps.is_empty());
        assert_eq!(r.pack, PackStats::default());
        assert_eq!(r.stats_since_secs, None);
        assert_eq!(r.live, None);
    }
    #[test]
    fn without_any_cell_metric_unavailable() {
        assert_eq!(report(&[]), CellReport::unavailable());
        // Kennzahlen allein (ohne eine Metrik je Zelle) reichen nicht.
        let r = report(&[
            ("v.b.soc", "98.5%"),
            ("v.e.on", "yes"),
            ("m.monotonic", "5Sec"),
        ]);
        assert_eq!(r, CellReport::unavailable());
        let u = CellReport::unavailable();
        assert!(!u.available);
        assert_eq!(u.live, None);
        assert!(u.cells.is_empty() && u.temps.is_empty());
        assert_eq!(u.stats_since_secs, None);
    }
    #[test]
    fn pack_stats_with_units() {
        let r = report(&[
            ("v.b.c.voltage", "4.135,4.108,4.136V"),
            ("v.b.soc", "98.5%"),
            ("xse.v.b.real.soc", "97.1%"),
            ("v.b.soh", "95.1175%"),
            ("v.b.voltage", "386.8V"),
            ("v.b.p.voltage.avg", "4.13031V"),
            ("v.b.p.voltage.min", "4.108V"),
            ("v.b.p.voltage.max", "4.136V"),
            ("v.b.p.voltage.stddev", "0.00583V"),
            ("v.b.p.voltage.stddev.max", "0.0100995V"),
            ("xse.v.b.p.voltage.min.cell", "2"),
            ("xse.v.b.p.voltage.max.cell", "3"),
            ("v.b.p.temp.avg", "15.67°C"),
            ("v.b.p.temp.min", "14.9688°C"),
            ("v.b.p.temp.max", "16.3906°C"),
            ("xse.v.b.p.capacity.min.cell", "2"),
            ("xse.v.b.p.capacity.max.cell", "1"),
            ("xse.v.b.p.capacity.quality", "0.750729"),
            ("xse.v.b.p.last.meas.days", "6"),
            ("m.monotonic", "2349908Sec"),
        ]);
        let p = &r.pack;
        assert_eq!(p.soc, Some(98.5));
        assert_eq!(p.real_soc, Some(97.1));
        assert_eq!(p.soh, Some(95.1175));
        assert_eq!(p.hv_voltage, Some(386.8));
        assert_eq!(p.voltage_avg, Some(4.13031));
        assert_eq!(p.voltage_min, Some(4.108));
        assert_eq!(p.voltage_max, Some(4.136));
        assert_eq!(p.voltage_stddev, Some(0.00583));
        assert_eq!(p.voltage_stddev_max, Some(0.0100995));
        assert_eq!((p.voltage_min_cell, p.voltage_max_cell), (Some(2), Some(3)));
        assert_eq!(p.temp_avg, Some(15.67));
        assert_eq!(p.temp_min, Some(14.9688));
        assert_eq!(p.temp_max, Some(16.3906));
        assert_eq!(
            (p.capacity_min_cell, p.capacity_max_cell),
            (Some(2), Some(1))
        );
        assert_eq!(p.capacity_quality, Some(0.750729));
        assert_eq!(p.last_meas_days, Some(6));
        assert_eq!(p.capacity_avg_ah, None);
        assert_eq!(r.stats_since_secs, Some(2349908));
        // Zellnummer jenseits der drei Zellen gilt nicht.
        let r = report(&[
            ("v.b.c.voltage", "4.1,4.1,4.1V"),
            ("xse.v.b.p.voltage.min.cell", "4"),
            ("xse.v.b.p.capacity.min.cell", "0"),
        ]);
        assert_eq!(r.pack.voltage_min_cell, None);
        assert_eq!(r.pack.capacity_min_cell, None);
    }
    #[test]
    fn freshness_from_ignition_charging_and_hv() {
        let live = |on: &str, charging: &str, hv: &str| {
            let mut pairs = vec![("v.b.c.voltage", "4.1V")];
            for (name, v) in [
                ("v.e.on", on),
                ("v.c.charging", charging),
                ("xse.v.b.hv.active", hv),
            ] {
                if v != "-" {
                    pairs.push((name, v));
                }
            }
            report(&pairs).live
        };
        // "-": Zeile fehlt, "": Metrik ohne Wert.
        assert_eq!(live("yes", "no", "no"), Some(true));
        assert_eq!(live("no", "yes", "no"), Some(true), "Laden");
        assert_eq!(live("no", "no", "yes"), Some(true), "HV aktiv");
        assert_eq!(live("no", "-", ""), Some(false));
        assert_eq!(live("no", "no", "no"), Some(false));
        assert_eq!(live("-", "no", "-"), Some(false));
        assert_eq!(live("", "-", "yes"), Some(true));
        assert_eq!(live("-", "-", "-"), None);
        assert_eq!(live("", "", ""), None);
        assert_eq!(live("on", "1", "true"), None);
    }
    #[test]
    fn cell_report_json_matches_frontend_contract() {
        // Feldnamen und Werte, die src/lib/types.ts erwartet.
        let r = report(&[
            ("v.b.c.voltage", "4.135,4.108V"),
            ("v.b.c.voltage.alert", "0,1"),
            ("xse.v.b.c.capacity", "18000,17806"),
            ("v.b.c.temp", "15.5°C"),
            ("v.e.on", "no"),
            ("xse.v.b.p.capacity.min.cell", "2"),
            ("m.monotonic", "120Sec"),
        ]);
        let v = serde_json::to_value(&r).expect("serialisierbar");
        assert_eq!(v["available"], true);
        assert_eq!(v["live"], false);
        assert_eq!(v["stats_since_secs"], 120);
        let cell = v["cells"][1].as_object().expect("Zelle");
        let mut keys: Vec<&str> = cell.keys().map(String::as_str).collect();
        keys.sort();
        let mut want = vec![
            "index",
            "voltage",
            "voltage_min",
            "voltage_max",
            "dev_max",
            "alert",
            "capacity_ah",
            "capacity_min_ah",
        ];
        want.sort();
        assert_eq!(keys, want);
        assert_eq!(v["cells"][1]["index"], 2);
        assert_eq!(
            v["cells"][1]["voltage"].as_f64().map(|x| x as f32),
            Some(4.108)
        );
        assert_eq!(v["cells"][1]["alert"], 1);
        assert!(v["cells"][1]["voltage_min"].is_null());
        let mut tkeys: Vec<&str> = v["temps"][0]
            .as_object()
            .expect("Fuehler")
            .keys()
            .map(String::as_str)
            .collect();
        tkeys.sort();
        assert_eq!(tkeys, ["alert", "index", "max", "min", "temp"]);
        let mut pkeys: Vec<&str> = v["pack"]
            .as_object()
            .expect("Pack")
            .keys()
            .map(String::as_str)
            .collect();
        pkeys.sort();
        let mut pwant = vec![
            "soc",
            "real_soc",
            "soh",
            "hv_voltage",
            "voltage_avg",
            "voltage_min",
            "voltage_max",
            "voltage_stddev",
            "voltage_stddev_max",
            "voltage_min_cell",
            "voltage_max_cell",
            "temp_avg",
            "temp_min",
            "temp_max",
            "capacity_avg_ah",
            "capacity_min_cell",
            "capacity_max_cell",
            "capacity_quality",
            "last_meas_days",
        ];
        pwant.sort();
        assert_eq!(pkeys, pwant);
        assert_eq!(v["pack"]["capacity_min_cell"], 2);
        assert!(v["pack"]["soc"].is_null());
        let v = serde_json::to_value(CellReport::unavailable()).unwrap();
        assert_eq!(v["available"], false);
        assert!(v["live"].is_null());
        assert_eq!(v["cells"], serde_json::json!([]));
        assert_eq!(v["temps"], serde_json::json!([]));
        assert!(v["stats_since_secs"].is_null());
        assert!(v["pack"]["soh"].is_null());
    }
}
