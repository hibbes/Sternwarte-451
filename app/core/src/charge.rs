//! Ladeprotokoll-Dateien des OVMS-Plugins (ovms-plugin/ladelog451.js) lesen: eine CSV je
//! Ladevorgang, Formatversion 1. Zeilenarten: K (Kopf), M (Messpunkt), Z (alle 93
//! Zellspannungen und 9 Temperaturen), L (verworfene Zeilen im Plugin), E (Ende).
//! Leere Felder sind Metriken ohne Wert; seit Plugin 1.1 fehlen beim Laden ohne Zuendung
//! Zellwerte (leere Felder in M, keine Z-Zeilen), das ist der Normalfall.

/// Anzahl Zellen und Temperaturfuehler im Z-Satz.
const CELLS: usize = 93;
const TEMPS: usize = 9;
/// Felder je Zeilenart (inklusive Kennbuchstabe).
const M_FIELDS: usize = 21;
const Z_FIELDS: usize = 2 + CELLS + TEMPS;
const L_FIELDS: usize = 3;
const E_FIELDS: usize = 4;
/// Abstand zweier Messpunkte in Sekunden, ab dem eine Luecke gemeldet wird.
const GAP_SECONDS: i64 = 180;
/// Unterstuetzte Formatversion.
const FORMAT: u32 = 1;

/// Ein Messpunkt (M-Zeile). Leere Felder sind `None`.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Sample {
    pub t: i64,
    pub soc: Option<f32>,
    pub real_soc: Option<f32>,
    pub volt: Option<f32>,
    pub amp: Option<f32>,
    pub kw: Option<f32>,
    pub kwh: Option<f32>,
    pub cell_min: Option<u16>,
    pub cell_max: Option<u16>,
    pub cell_mean: Option<u16>,
    pub cell_sd: Option<f32>,
    /// Nummer der tiefsten und hoechsten Zelle, 1-basiert.
    pub min_cell: Option<u8>,
    pub max_cell: Option<u8>,
    pub temp_min: Option<f32>,
    pub temp_max: Option<f32>,
    pub charger_plate: Option<f32>,
    pub charger_socket: Option<f32>,
    pub charger_hv: Option<f32>,
    pub v12: Option<f32>,
    pub state: String,
}

/// Alle Zellspannungen (mV, Zelle 1 zuerst) und Temperaturen (°C) zu einem Zeitpunkt.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct CellVector {
    pub t: i64,
    pub mv: Vec<u16>,
    pub temp: Vec<f32>,
}

/// Ein gelesener Ladevorgang.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct ChargeSession {
    /// Dateien, aus denen der Vorgang stammt (nach dem Zusammenfuehren mehrere).
    pub files: Vec<String>,
    pub file: String,
    pub format: u32,
    pub charge_type: String,
    pub samples: Vec<Sample>,
    pub vectors: Vec<CellVector>,
    /// Anzahl der vom Plugin verworfenen Zeilen (L-Zeilen).
    pub lost: u32,
    /// Luecken zwischen zwei Messpunkten ueber 180 s: (Ende des Vorgaengers, Beginn).
    pub gaps: Vec<(i64, i64)>,
    /// E-Zeile: (Zeit, Fahrzeugzustand, Grund). `None`, solange der Vorgang offen ist.
    pub closed: Option<(i64, String, String)>,
    pub problems: Vec<String>,
}

/// Leeres Feld ist `None`, ein nicht lesbarer Wert ist ein Fehler (ganze Zeile verwerfen).
fn opt<T: std::str::FromStr>(field: &str) -> Result<Option<T>, ()> {
    if field.is_empty() {
        Ok(None)
    } else {
        field.parse().map(Some).map_err(|_| ())
    }
}

fn parse_sample(f: &[&str]) -> Result<Sample, ()> {
    Ok(Sample {
        t: f[1].parse().map_err(|_| ())?,
        soc: opt(f[2])?,
        real_soc: opt(f[3])?,
        volt: opt(f[4])?,
        amp: opt(f[5])?,
        kw: opt(f[6])?,
        kwh: opt(f[7])?,
        cell_min: opt(f[8])?,
        cell_max: opt(f[9])?,
        cell_mean: opt(f[10])?,
        cell_sd: opt(f[11])?,
        min_cell: opt(f[12])?,
        max_cell: opt(f[13])?,
        temp_min: opt(f[14])?,
        temp_max: opt(f[15])?,
        charger_plate: opt(f[16])?,
        charger_socket: opt(f[17])?,
        charger_hv: opt(f[18])?,
        v12: opt(f[19])?,
        state: f[20].to_string(),
    })
}

fn parse_vector(f: &[&str]) -> Result<CellVector, ()> {
    let t = f[1].parse().map_err(|_| ())?;
    let mv = f[2..2 + CELLS]
        .iter()
        .map(|x| x.parse().map_err(|_| ()))
        .collect::<Result<Vec<u16>, ()>>()?;
    let temp = f[2 + CELLS..]
        .iter()
        .map(|x| x.parse().map_err(|_| ()))
        .collect::<Result<Vec<f32>, ()>>()?;
    Ok(CellVector { t, mv, temp })
}

/// Liest den Text einer Ladeprotokoll-Datei. Endet er nicht mit `\n`, gilt die letzte Zeile als
/// abgeschnitten (Plugin schreibt jede Zeile mit `\n`) und wird ohne Meldung ignoriert.
/// Zeilen mit falscher Feldanzahl oder unlesbaren Werten werden verworfen und in
/// `problems` genannt. Eine andere Formatversion als 1 wird gemeldet, der Rest nicht gelesen.
pub fn parse_session(file: &str, text: &str) -> ChargeSession {
    let mut s = ChargeSession {
        files: vec![file.to_string()],
        file: file.to_string(),
        format: 0,
        charge_type: String::new(),
        samples: Vec::new(),
        vectors: Vec::new(),
        lost: 0,
        gaps: Vec::new(),
        closed: None,
        problems: Vec::new(),
    };
    let mut lines: Vec<&str> = text.split('\n').collect();
    // Letztes Element: leer (Text endet mit \n) oder abgeschnittene Zeile.
    lines.pop();
    for (i, line) in lines.iter().enumerate() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let nr = i + 1;
        let f: Vec<&str> = line.split(',').collect();
        let kind = f[0];
        let (need, known) = match kind {
            "K" => (0, true),
            "M" => (M_FIELDS, true),
            "Z" => (Z_FIELDS, true),
            "L" => (L_FIELDS, true),
            "E" => (E_FIELDS, true),
            _ => (0, false),
        };
        if !known {
            s.problems.push(format!("Zeile {nr}: unbekannte Zeilenart"));
            continue;
        }
        if kind == "K" {
            if s.format != 0 {
                continue;
            }
            s.format = f.get(1).and_then(|x| x.parse().ok()).unwrap_or(0);
            if s.format != FORMAT {
                s.problems
                    .push(format!("Formatversion {} wird nicht gelesen", f.get(1).unwrap_or(&"")));
                return s;
            }
            s.charge_type = f.get(3).unwrap_or(&"").to_string();
            continue;
        }
        if s.format == 0 {
            s.problems.push("Kopfzeile K fehlt".to_string());
            return s;
        }
        if f.len() != need {
            s.problems.push(format!(
                "Zeile {nr} ({kind}): {} statt {need} Felder, verworfen",
                f.len()
            ));
            continue;
        }
        let ok = match kind {
            "M" => parse_sample(&f).map(|m| {
                if let Some(prev) = s.samples.last() {
                    if m.t - prev.t > GAP_SECONDS {
                        s.gaps.push((prev.t, m.t));
                    }
                }
                s.samples.push(m);
            }),
            "Z" => parse_vector(&f).map(|v| s.vectors.push(v)),
            "L" => f[2].parse::<u32>().map(|n| s.lost += n).map_err(|_| ()),
            _ => f[1].parse::<i64>().map_err(|_| ()).map(|t| {
                s.closed = Some((t, f[2].to_string(), f[3].to_string()));
            }),
        };
        if ok.is_err() {
            s.problems
                .push(format!("Zeile {nr} ({kind}): unlesbarer Wert, verworfen"));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMPLETE: &str = include_str!("../testdata/charge_complete.csv");
    const OPEN: &str = include_str!("../testdata/charge_open.csv");
    const GAP: &str = include_str!("../testdata/charge_gap.csv");
    const LOST: &str = include_str!("../testdata/charge_lost.csv");
    const NOCELLS: &str = include_str!("../testdata/charge_nocells.csv");

    fn count(text: &str, kind: char) -> usize {
        text.lines().filter(|l| l.starts_with(kind)).count()
    }

    #[test]
    fn complete_file_is_closed_and_counted() {
        let s = parse_session("20261205-1000.csv", COMPLETE);
        assert_eq!(s.format, 1);
        assert_eq!(s.charge_type, "type2");
        assert_eq!(s.file, "20261205-1000.csv");
        assert_eq!(s.files, vec!["20261205-1000.csv".to_string()]);
        assert_eq!(s.samples.len(), count(COMPLETE, 'M'));
        assert_eq!(s.vectors.len(), count(COMPLETE, 'Z'));
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        let (t, state, reason) = s.closed.expect("E-Zeile");
        assert!(t > s.samples.last().unwrap().t);
        assert_eq!(state, "done");
        assert_eq!(reason, "charging_no");
        assert!(s.gaps.is_empty());
        assert_eq!(s.lost, 0);
        let first = &s.samples[0];
        assert_eq!(first.t, 1796470000);
        assert_eq!(first.soc, Some(30.0));
        assert_eq!(first.min_cell, Some(62));
        assert_eq!(first.state, "charging");
        assert_eq!(first.charger_hv, Some(351.1));
        let v = &s.vectors[0];
        assert_eq!(v.mv.len(), 93);
        assert_eq!(v.temp.len(), 9);
        assert!(v.mv[61] < v.mv[0] - 20);
    }

    #[test]
    fn open_file_ignores_truncated_last_line() {
        let s = parse_session("a.csv", OPEN);
        assert!(s.closed.is_none());
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        assert_eq!(s.samples.len(), count(OPEN, 'M') - 1);
    }

    #[test]
    fn last_line_without_newline_counts_as_truncated() {
        // Ohne abschliessendes \n gilt die letzte Zeile als abgeschnitten (R3).
        let s = parse_session("a.csv", "K,1,1.0,type2,standard,12\nE,5,done,pilot_off");
        assert!(s.closed.is_none());
        let s = parse_session("a.csv", "K,1,1.0,type2,standard,12\nE,5,done,pilot_off\n");
        assert_eq!(s.closed, Some((5, "done".into(), "pilot_off".into())));
    }

    #[test]
    fn gap_over_180_seconds_is_reported() {
        let s = parse_session("a.csv", GAP);
        assert_eq!(s.gaps.len(), 1);
        let (from, to) = s.gaps[0];
        assert!(to - from > 180);
        assert!(s.samples.iter().any(|m| m.t == from));
        assert!(s.samples.iter().any(|m| m.t == to));
        // Normale Abstaende (60 s) sind keine Luecke.
        assert!(parse_session("a.csv", COMPLETE).gaps.is_empty());
    }

    #[test]
    fn lost_line_is_counted() {
        let s = parse_session("a.csv", LOST);
        assert_eq!(s.lost, 3);
        assert!(s.problems.is_empty(), "{:?}", s.problems);
    }

    #[test]
    fn unknown_format_is_reported_and_rest_empty() {
        let text = COMPLETE.replacen("K,1,", "K,2,", 1);
        let s = parse_session("a.csv", &text);
        assert_eq!(s.format, 2);
        assert_eq!(s.problems.len(), 1);
        assert!(s.problems[0].contains('2'));
        assert!(s.samples.is_empty() && s.vectors.is_empty());
        assert!(s.closed.is_none() && s.gaps.is_empty());
    }

    #[test]
    fn z_line_with_92_cells_is_dropped_and_named() {
        let mut lines: Vec<String> = COMPLETE.lines().map(String::from).collect();
        let z = lines.iter().position(|l| l.starts_with('Z')).unwrap();
        let mut fields: Vec<&str> = lines[z].split(',').collect();
        fields.remove(10);
        lines[z] = fields.join(",");
        let text = lines.join("\n") + "\n";
        let s = parse_session("a.csv", &text);
        assert_eq!(s.vectors.len(), count(COMPLETE, 'Z') - 1);
        assert_eq!(s.problems.len(), 1);
        assert!(s.problems[0].contains('Z'));
        assert_eq!(s.samples.len(), count(COMPLETE, 'M'));
    }

    #[test]
    fn plugin_1_1_file_without_cells_parses_cleanly() {
        let s = parse_session("a.csv", NOCELLS);
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        assert!(s.vectors.is_empty());
        assert_eq!(s.samples.len(), count(NOCELLS, 'M'));
        let m = &s.samples[0];
        assert_eq!(m.soc, Some(57.0));
        assert!(m.kwh.is_some());
        assert_eq!(m.cell_min, None);
        assert_eq!(m.cell_sd, None);
        assert_eq!(m.min_cell, None);
        assert_eq!(m.temp_min, None);
        assert_eq!(m.charger_plate, None);
        assert_eq!(m.charger_hv, None);
        assert!(m.v12.is_some());
    }

    #[test]
    fn broken_line_in_the_middle_is_dropped_and_named() {
        let text = "K,1,1.0,type2,standard,12\nM,1,2,3\nE,9,done,pilot_off\n";
        let s = parse_session("a.csv", text);
        assert!(s.samples.is_empty());
        assert_eq!(s.problems.len(), 1);
        assert!(s.problems[0].contains('M'));
        assert!(s.closed.is_some());
    }
}
