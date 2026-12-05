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

/// Dateiname eines Ladevorgangs: genau `^[0-9]{8}-[0-9]{4}\.csv$`. Nur solche Namen
/// gelangen je in einen Pfad (auf der SD-Karte oder lokal); die Regel ist loeschrelevant.
pub fn valid_name(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 17
        && b[..8].iter().all(u8::is_ascii_digit)
        && b[8] == b'-'
        && b[9..13].iter().all(u8::is_ascii_digit)
        && &b[13..] == b".csv"
}

/// Eine Ladedatei, die die App schon lokal gespeichert hat (fuer die Holen-Sitzung).
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct LocalFile {
    /// Dateiname auf der SD-Karte (`JJJJMMTT-HHMM.csv`).
    pub name: String,
    /// Groesse der lokalen Kopie in Byte.
    pub bytes: u64,
    /// Die lokale Kopie hat eine E-Zeile.
    pub closed: bool,
    /// Die Kopie wurde geholt, als schon eine juengere Ladedatei gelistet war (oder sie hat
    /// eine E-Zeile): die Datei wird nicht mehr beschrieben. Nur das erlaubt es, eine Kopie
    /// ohne E-Zeile auf dem Modul zu loeschen.
    pub final_copy: bool,
    /// Die lokale Kopie liest sich ohne Probleme (Format 1, keine verworfene Zeile). Eine
    /// Kopie mit Problemen wird auf dem Modul nie geloescht: Name und Groesse allein sagen
    /// nicht, ob der Inhalt stimmt.
    pub clean: bool,
}

/// Was eine Holen-Sitzung auf der SD-Karte tut: `rm` (lokal gesichert, darf weg), `cat`
/// (holen, aelteste zuerst, hoechstens 5), `mismatch` (fertige lokale Kopie, abgeschlossen oder
/// endgueltig, aber groesser als gelistet: bleibt, wird nur gemeldet), `more` wenn mehr als 5 zu holen waeren.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct FetchPlan {
    pub rm: Vec<String>,
    pub cat: Vec<String>,
    pub mismatch: Vec<String>,
    pub more: bool,
}

/// Eine geholte Datei: Name, Text (genau wie vom Modul, auch ohne Zeilenende am Schluss)
/// und ob sie endgueltig ist (E-Zeile, oder beim Holen war eine juengere Ladedatei gelistet).
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct FetchedFile {
    pub name: String,
    pub text: String,
    pub final_copy: bool,
}

/// Ergebnis einer Holen-Sitzung. `available` false: die Sitzung kam nicht zustande (`note`
/// sagt warum). `fetched`: Dateiname und Inhalt; `failed`: Dateien, die nicht lesbar oder
/// nicht loeschbar waren.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct FetchReport {
    pub available: bool,
    pub listed: usize,
    pub removed: Vec<String>,
    pub fetched: Vec<FetchedFile>,
    pub failed: Vec<String>,
    /// Fertige lokale Kopien (abgeschlossen oder endgueltig), die groesser sind als gelistet:
    /// nicht geloescht, nicht neu geholt.
    pub mismatch: Vec<String>,
    pub more: bool,
    pub note: Option<String>,
}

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

/// Alle Zellspannungen (mV, Zelle 1 zuerst) und Temperaturen (°C, `None` = Fuehler veraltet)
/// zu einem Zeitpunkt. Das Plugin schreibt die Temperaturen als ganze Zahlen in 0,1 °C.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct CellVector {
    pub t: i64,
    pub mv: Vec<u16>,
    pub temp: Vec<Option<f64>>,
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
        .map(|x| opt::<i32>(x).map(|o| o.map(|d| f64::from(d) / 10.0)))
        .collect::<Result<Vec<Option<f64>>, ()>>()?;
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
                s.problems.push(format!(
                    "Formatversion {} wird nicht gelesen",
                    f.get(1).unwrap_or(&"")
                ));
                return s;
            }
            s.charge_type = f.get(3).unwrap_or(&"").to_string();
            continue;
        }
        // Nach einem Pufferueberlauf steht die L-Zeile vor K (Plugin: flush).
        if s.format == 0 && kind != "L" {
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

/// Folgt eine Datei weniger als so viele Sekunden nach dem letzten Messpunkt der vorigen
/// (ohne E-Zeile), gehoeren beide zu einem Ladevorgang (Skript-Neuladen mitten im Laden).
const JOIN_SECONDS: i64 = 300;
/// Hoechster angezeigter Ladestand fuer die Auswahl des Zellvektors der schwaechsten Zellen.
const WEAKEST_BELOW_SOC: f32 = 90.0;
/// So viele Punkte darf der Ladestand vom gesuchten abweichen (Spreizung bei 50 %, Trend).
const SOC_TOLERANCE: f32 = 5.0;

/// Auswertung eines Ladevorgangs. Alles, was von leeren Feldern oder fehlenden Zellwerten
/// abhaengt, ist `Option` oder leer.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Summary {
    /// Zeit des ersten Messpunkts (Unix-Sekunden), 0 ohne Messpunkte.
    pub start: i64,
    /// Dauer vom ersten bis zum letzten Messpunkt in Minuten.
    pub minutes: Option<f32>,
    pub soc_from: Option<f32>,
    pub soc_to: Option<f32>,
    pub real_soc_from: Option<f32>,
    pub real_soc_to: Option<f32>,
    /// Summe der Teilmaxima von v.c.kwh (faellt der Zaehler, begann ein neuer Teil).
    pub kwh: Option<f32>,
    /// Mittel und Hoechstwert der Ladeleistung als Betrag (Laden ist negativ).
    pub kw_mean: Option<f32>,
    pub kw_max: Option<f32>,
    /// Zellspannungsspreizung (max minus min, mV) am Anfang, bei etwa 50 % und am Ende.
    pub spread_start_mv: Option<i32>,
    pub spread_50_mv: Option<i32>,
    pub spread_end_mv: Option<i32>,
    /// Fuenf Zellen (Nummer 1-basiert, Abweichung vom Mittel in mV), tiefste zuerst.
    pub weakest: Vec<(u8, i32)>,
    pub temp_max: Option<f32>,
    pub charger_plate_max: Option<f32>,
    pub charger_socket_max: Option<f32>,
    pub closed: bool,
    pub files: Vec<String>,
}

/// Zeit des letzten Messpunkts, ohne Messpunkte der letzte Zellvektor.
fn last_t(s: &ChargeSession) -> i64 {
    s.samples
        .last()
        .map(|m| m.t)
        .or_else(|| s.vectors.last().map(|v| v.t))
        .unwrap_or(0)
}

fn first_t(s: &ChargeSession) -> i64 {
    s.samples
        .first()
        .map(|m| m.t)
        .or_else(|| s.vectors.first().map(|v| v.t))
        .unwrap_or(0)
}

/// Fuehrt Dateien eines durch Skript-Neuladen unterbrochenen Ladevorgangs zusammen und
/// sortiert nach Startzeit. Dateien ohne lesbaren Inhalt werden uebersprungen.
pub fn merge(sessions: Vec<ChargeSession>) -> Vec<ChargeSession> {
    let mut all: Vec<ChargeSession> = sessions
        .into_iter()
        .filter(|s| !s.samples.is_empty() || !s.vectors.is_empty())
        .collect();
    all.sort_by_key(first_t);
    let mut out: Vec<ChargeSession> = Vec::new();
    for next in all {
        match out.last_mut() {
            Some(cur) if cur.closed.is_none() && first_t(&next) - last_t(cur) < JOIN_SECONDS => {
                cur.gaps.push((last_t(cur), first_t(&next)));
                cur.gaps.extend(next.gaps);
                cur.files.extend(next.files);
                cur.samples.extend(next.samples);
                cur.vectors.extend(next.vectors);
                cur.lost += next.lost;
                cur.closed = next.closed;
                cur.problems.extend(next.problems);
            }
            _ => out.push(next),
        }
    }
    out
}

/// Ladestand eines Zellvektors: der M-Zeile mit gleichem t, sonst der zeitlich naechsten.
pub fn vector_soc(s: &ChargeSession, v: &CellVector) -> Option<f32> {
    if let Some(m) = s.samples.iter().find(|m| m.t == v.t && m.soc.is_some()) {
        return m.soc;
    }
    s.samples
        .iter()
        .filter(|m| m.soc.is_some())
        .min_by_key(|m| (m.t - v.t).abs())
        .and_then(|m| m.soc)
}

fn max_of(values: impl Iterator<Item = f32>) -> Option<f32> {
    values.fold(None, |acc, x| Some(acc.map_or(x, |a: f32| a.max(x))))
}

/// Abweichung jeder Zelle vom Mittel des Vektors in mV (Index 0 = Zelle 1).
fn deviations(v: &CellVector) -> Vec<i32> {
    let mean = v.mv.iter().map(|&x| x as f32).sum::<f32>() / v.mv.len().max(1) as f32;
    v.mv.iter()
        .map(|&x| (x as f32 - mean).round() as i32)
        .collect()
}

fn spread(m: &Sample) -> Option<i32> {
    Some(m.cell_max? as i32 - m.cell_min? as i32)
}

pub fn summary(s: &ChargeSession) -> Summary {
    let socs = || s.samples.iter().filter_map(|m| m.soc);
    let reals = || s.samples.iter().filter_map(|m| m.real_soc);
    let kws: Vec<f32> = s
        .samples
        .iter()
        .filter_map(|m| m.kw)
        .map(f32::abs)
        .collect();
    // kWh: Teilmaxima summieren, ein Rueckgang des Zaehlers beginnt einen neuen Teil.
    let kwh = {
        let mut total = 0.0f32;
        let mut part: Option<f32> = None;
        for k in s.samples.iter().filter_map(|m| m.kwh) {
            match part {
                Some(p) if k < p => {
                    total += p;
                    part = Some(k);
                }
                Some(p) => part = Some(p.max(k)),
                None => part = Some(k),
            }
        }
        part.map(|p| total + p)
    };
    let with_cells = || s.samples.iter().filter(|m| spread(m).is_some());
    let spread_50_mv = with_cells()
        .filter_map(|m| Some((m, (m.soc? - 50.0).abs())))
        .filter(|(_, d)| *d <= SOC_TOLERANCE)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .and_then(|(m, _)| spread(m));
    // Vektor der schwaechsten Zellen: letzter unter 90 %, sonst der letzte.
    let weak_vec = s
        .vectors
        .iter()
        .rev()
        .find(|v| vector_soc(s, v).is_some_and(|x| x < WEAKEST_BELOW_SOC))
        .or_else(|| s.vectors.last());
    let weakest = weak_vec
        .map(|v| {
            let mut d: Vec<(u8, i32)> = deviations(v)
                .into_iter()
                .enumerate()
                .map(|(i, x)| ((i + 1) as u8, x))
                .collect();
            d.sort_by_key(|w| w.1);
            d.truncate(5);
            d
        })
        .unwrap_or_default();
    Summary {
        start: first_t(s),
        minutes: match (s.samples.first(), s.samples.last()) {
            (Some(a), Some(b)) => Some((b.t - a.t) as f32 / 60.0),
            _ => None,
        },
        soc_from: socs().next(),
        soc_to: socs().next_back(),
        real_soc_from: reals().next(),
        real_soc_to: reals().next_back(),
        kwh,
        kw_mean: if kws.is_empty() {
            None
        } else {
            Some(kws.iter().sum::<f32>() / kws.len() as f32)
        },
        kw_max: max_of(kws.iter().copied()),
        spread_start_mv: with_cells().next().and_then(spread),
        spread_50_mv,
        spread_end_mv: with_cells().next_back().and_then(spread),
        weakest,
        temp_max: max_of(s.samples.iter().filter_map(|m| m.temp_max)),
        charger_plate_max: max_of(s.samples.iter().filter_map(|m| m.charger_plate)),
        charger_socket_max: max_of(s.samples.iter().filter_map(|m| m.charger_socket)),
        closed: s.closed.is_some(),
        files: s.files.clone(),
    }
}

/// Ein Punkt des Zelltrends: Zellvektor eines Ladevorgangs nahe dem gesuchten Ladestand.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct TrendPoint {
    /// Startzeit des Ladevorgangs.
    pub start: i64,
    /// Ladestand des gewaehlten Vektors.
    pub soc: f32,
    /// Abweichung je Zelle vom Mittel in mV (Index 0 = Zelle 1).
    pub dev_mv: Vec<i32>,
}

/// Je Ladevorgang der Zellvektor, dessen Ladestand am naechsten an `soc` liegt, hoechstens
/// 5 Punkte daneben. Vorgaenge ohne Zellwerte oder ohne Vektor in der Naehe liefern keinen Punkt.
pub fn cell_trend(sessions: &[ChargeSession], soc: f32) -> Vec<TrendPoint> {
    sessions
        .iter()
        .filter_map(|s| {
            let (v, x) = s
                .vectors
                .iter()
                .filter_map(|v| Some((v, vector_soc(s, v)?)))
                .filter(|(_, x)| (x - soc).abs() <= SOC_TOLERANCE)
                .min_by(|a, b| (a.1 - soc).abs().total_cmp(&(b.1 - soc).abs()))?;
            Some(TrendPoint {
                start: first_t(s),
                soc: x,
                dev_mv: deviations(v),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Hilfen fuer Auswertungstests: kleine Sessions aus Textzeilen.
    fn m(t: i64, soc: f32, kw: f32, kwh: f32) -> String {
        format!("M,{t},{soc},{soc},351.8,6.0,{kw},{kwh},3500,3510,3505,3.0,62,21,8.6,12.2,5,7,351.1,15.15,charging\n")
    }
    fn z(t: i64) -> String {
        let cells = vec!["3500"; 93].join(",");
        let temps = ["100"; 9].join(",");
        format!("Z,{t},{cells},{temps}\n")
    }
    fn sess(file: &str, body: &str, end: Option<i64>) -> ChargeSession {
        let mut text = format!("K,1,1.0,type2,standard,12\n{body}");
        if let Some(t) = end {
            text += &format!("E,{t},done,charging_no\n");
        }
        parse_session(file, &text)
    }
    fn two_files(second_start: i64, first_end: Option<i64>) -> Vec<ChargeSession> {
        let a = sess(
            "a.csv",
            &(m(1000, 40.0, -2.0, 1.0) + &m(1060, 41.0, -2.0, 1.1)),
            first_end,
        );
        let b = sess(
            "b.csv",
            &(m(second_start, 42.0, -2.0, 0.1) + &m(second_start + 60, 43.0, -2.0, 0.2)),
            None,
        );
        vec![b, a]
    }

    #[test]
    fn summary_of_complete_file() {
        let s = parse_session("a.csv", COMPLETE);
        let u = summary(&s);
        assert_eq!(u.start, 1796470000);
        assert_eq!(u.minutes, Some((119 * 60) as f32 / 60.0));
        assert_eq!(u.soc_from, Some(30.0));
        assert_eq!(u.soc_to, Some(89.5));
        assert_eq!(u.real_soc_from, Some(36.5));
        assert!(u.closed);
        assert_eq!(u.files, vec!["a.csv".to_string()]);
        let last_kwh = s.samples.last().unwrap().kwh.unwrap();
        assert_eq!(u.kwh, Some(last_kwh));
        assert!(last_kwh > 4.0);
        let max = s
            .samples
            .iter()
            .filter_map(|x| x.kw)
            .map(f32::abs)
            .fold(0.0, f32::max);
        assert_eq!(u.kw_max, Some(max));
        let mean = u.kw_mean.unwrap();
        assert!(mean > 0.0 && mean <= max + 1e-3, "{mean}");
        assert_eq!(u.temp_max, Some(12.2));
        assert!(u.charger_plate_max.is_some() && u.charger_socket_max.is_some());
    }

    #[test]
    fn summary_spreads_and_weakest_cells() {
        let s = parse_session("a.csv", COMPLETE);
        let u = summary(&s);
        let first = &s.samples[0];
        assert_eq!(
            u.spread_start_mv,
            Some((first.cell_max.unwrap() - first.cell_min.unwrap()) as i32)
        );
        let at50 = s.samples.iter().find(|x| x.soc == Some(50.0)).unwrap();
        assert_eq!(
            u.spread_50_mv,
            Some((at50.cell_max.unwrap() - at50.cell_min.unwrap()) as i32)
        );
        let last = s.samples.last().unwrap();
        assert_eq!(
            u.spread_end_mv,
            Some((last.cell_max.unwrap() - last.cell_min.unwrap()) as i32)
        );
        assert_eq!(u.weakest.len(), 5);
        let nums: Vec<u8> = u.weakest.iter().map(|w| w.0).collect();
        for c in [62u8, 63, 93] {
            assert!(nums.contains(&c), "{nums:?}");
        }
        assert!(u.weakest.iter().all(|w| w.1 < 0));
        assert!(u.weakest.windows(2).all(|p| p[0].1 <= p[1].1));
    }

    #[test]
    fn weakest_uses_last_vector_below_90_percent() {
        // Letzter Vektor bei 95 %: wird uebergangen, der bei 80 % zaehlt.
        let mut low = vec!["3500"; 93];
        low[6] = "3400";
        let temps = ["100"; 9].join(",");
        let body = m(1000, 80.0, -2.0, 1.0)
            + &format!("Z,1000,{},{temps}\n", low.join(","))
            + &m(1060, 95.0, -2.0, 1.1)
            + &z(1060);
        let u = summary(&sess("a.csv", &body, None));
        assert_eq!(u.weakest[0].0, 7);
        // Nur ein Vektor, ueber 90 %: er wird trotzdem genommen.
        let body = m(1000, 95.0, -2.0, 1.0) + &z(1000);
        assert_eq!(summary(&sess("a.csv", &body, None)).weakest.len(), 5);
    }

    #[test]
    fn summary_without_cells_is_none_and_empty() {
        let s = parse_session("a.csv", NOCELLS);
        let u = summary(&s);
        assert!(u.weakest.is_empty());
        assert_eq!(u.spread_start_mv, None);
        assert_eq!(u.spread_50_mv, None);
        assert_eq!(u.spread_end_mv, None);
        assert_eq!(u.temp_max, None);
        assert_eq!(u.charger_plate_max, None);
        assert_eq!(u.charger_socket_max, None);
        assert!(!u.closed);
        assert!(u.kwh.is_some() && u.kw_max.is_some() && u.soc_from == Some(57.0));
        assert!(cell_trend(&[s], 57.0).is_empty());
    }

    #[test]
    fn spread_50_needs_a_sample_within_5_points() {
        let body = m(1000, 70.0, -2.0, 1.0) + &m(1060, 71.0, -2.0, 1.1);
        let u = summary(&sess("a.csv", &body, None));
        assert_eq!(u.spread_50_mv, None);
        assert_eq!(u.spread_start_mv, Some(10));
    }

    #[test]
    fn kwh_sums_segment_maxima_after_restart() {
        let body = m(1000, 40.0, -2.0, 1.0)
            + &m(1060, 41.0, -2.0, 1.5)
            + &m(1120, 42.0, -2.0, 0.1)
            + &m(1180, 43.0, -2.0, 0.4);
        let u = summary(&sess("a.csv", &body, None));
        assert!((u.kwh.unwrap() - 1.9).abs() < 1e-4);
    }

    #[test]
    fn empty_session_gives_empty_summary_without_panic() {
        let s = parse_session("a.csv", "");
        assert_eq!(s.format, 0);
        let u = summary(&s);
        assert_eq!(u.minutes, None);
        assert_eq!(u.kwh, None);
        assert!(u.weakest.is_empty());
        assert!(merge(vec![s.clone()]).is_empty());
        assert!(cell_trend(&[s], 50.0).is_empty());
    }

    #[test]
    fn merge_joins_files_200_seconds_apart() {
        // a endet bei 1060, b beginnt bei 1260 (200 s), a ohne E-Zeile.
        let out = merge(two_files(1260, None));
        assert_eq!(out.len(), 1);
        let s = &out[0];
        assert_eq!(s.files, vec!["a.csv".to_string(), "b.csv".to_string()]);
        assert_eq!(s.samples.len(), 4);
        assert_eq!(s.gaps, vec![(1060, 1260)]);
        assert!(s.closed.is_none());
        // kWh ueber den Neustart: 1.1 + 0.2
        assert!((summary(s).kwh.unwrap() - 1.3).abs() < 1e-4);
    }

    #[test]
    fn merge_keeps_files_apart_at_400_seconds_or_with_end_line() {
        assert_eq!(merge(two_files(1460, None)).len(), 2);
        assert_eq!(merge(two_files(1260, Some(1100))).len(), 2);
        let sorted = merge(two_files(1460, None));
        assert_eq!(sorted[0].file, "a.csv");
    }

    #[test]
    fn merge_takes_end_line_of_the_last_part() {
        let a = sess("a.csv", &m(1000, 40.0, -2.0, 1.0), None);
        let b = sess("b.csv", &m(1100, 41.0, -2.0, 0.1), None);
        let c = sess("c.csv", &m(1200, 42.0, -2.0, 0.1), Some(1300));
        let out = merge(vec![c, a, b]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].files.len(), 3);
        assert!(summary(&out[0]).closed);
    }

    #[test]
    fn trend_picks_nearest_vector_within_5_points() {
        let s = parse_session("a.csv", COMPLETE);
        let t = cell_trend(std::slice::from_ref(&s), 50.0);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].start, 1796470000);
        assert_eq!(t[0].soc, 50.0);
        assert_eq!(t[0].dev_mv.len(), 93);
        assert!(t[0].dev_mv[61] < -10 && t[0].dev_mv[62] < -10 && t[0].dev_mv[92] < -10);
        assert_eq!(cell_trend(std::slice::from_ref(&s), 80.0)[0].soc, 80.0);
        // Kein Vektor in der Naehe: weit ueber dem Ende (89.5) und unter dem Anfang (30).
        assert!(cell_trend(std::slice::from_ref(&s), 98.0).is_empty());
        assert!(cell_trend(&[s], 20.0).is_empty());
    }

    #[test]
    fn trend_uses_nearest_sample_when_times_differ() {
        let body = m(1000, 60.0, -2.0, 1.0) + &z(1030) + &m(1060, 62.0, -2.0, 1.1);
        let t = cell_trend(&[sess("a.csv", &body, None)], 60.0);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].soc, 60.0);
        assert!(t[0].dev_mv.iter().all(|d| *d == 0));
    }

    const COMPLETE: &str = include_str!("../testdata/charge_complete.csv");
    const OPEN: &str = include_str!("../testdata/charge_open.csv");
    const GAP: &str = include_str!("../testdata/charge_gap.csv");
    const LOST: &str = include_str!("../testdata/charge_lost.csv");
    const NOCELLS: &str = include_str!("../testdata/charge_nocells.csv");
    const OVERFLOW: &str = include_str!("../testdata/charge_overflow.csv");
    const STALETEMP: &str = include_str!("../testdata/charge_staletemp.csv");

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

    #[test]
    fn vector_temperatures_are_tenths_of_a_degree() {
        let s = parse_session("a.csv", COMPLETE);
        let v = &s.vectors[0];
        assert_eq!(v.temp.len(), 9);
        assert_eq!(v.temp[0], Some(8.6));
        assert_eq!(v.temp[8], Some(12.2));
        assert!(v
            .temp
            .iter()
            .all(|t| t.is_some_and(|x| (8.0..13.0).contains(&x))));
    }

    #[test]
    fn empty_temperature_fields_keep_the_vector() {
        let s = parse_session("a.csv", STALETEMP);
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        assert_eq!(s.vectors.len(), count(STALETEMP, 'Z'));
        assert!(!s.vectors.is_empty());
        let v = &s.vectors[0];
        assert_eq!(v.mv.len(), 93);
        assert_eq!(v.temp, vec![None; 9]);
        assert!(!summary(&s).weakest.is_empty());
        assert!(!cell_trend(&[s], 60.0).is_empty());
    }

    #[test]
    fn single_empty_temperature_field_is_none_and_garbage_drops_the_line() {
        let mut lines: Vec<String> = COMPLETE.lines().map(String::from).collect();
        let z = lines.iter().position(|l| l.starts_with('Z')).unwrap();
        let mut f: Vec<String> = lines[z].split(',').map(String::from).collect();
        let last = f.len() - 1;
        f[last] = String::new();
        lines[z] = f.join(",");
        let s = parse_session("a.csv", &(lines.join("\n") + "\n"));
        assert_eq!(s.vectors[0].temp[8], None);
        assert_eq!(s.vectors[0].temp[0], Some(8.6));
        f[last] = "heiss".into();
        lines[z] = f.join(",");
        let s = parse_session("a.csv", &(lines.join("\n") + "\n"));
        assert_eq!(s.problems.len(), 1);
    }

    #[test]
    fn file_starting_with_lost_line_before_k_is_readable() {
        let s = parse_session("a.csv", OVERFLOW);
        assert_eq!(s.format, 1);
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        assert!(OVERFLOW.starts_with("L,"));
        let n: u32 = OVERFLOW
            .lines()
            .next()
            .unwrap()
            .split(',')
            .nth(2)
            .unwrap()
            .parse()
            .unwrap();
        assert!(n > 0);
        assert_eq!(s.lost, n);
        assert_eq!(s.samples.len(), count(OVERFLOW, 'M'));
        assert!(s.closed.is_some());
        // Eine andere Zeile vor K bleibt ein Fehler.
        let bad = parse_session("a.csv", "M,1,2\nK,1,1.1,type2,standard,12\n");
        assert_eq!(bad.format, 0);
        assert!(bad.problems.iter().any(|p| p.contains("Kopfzeile")));
    }
}
