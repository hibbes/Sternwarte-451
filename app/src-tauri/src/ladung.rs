//! Ladeprotokoll: lokale Ablage der vom OVMS geholten Dateien und die beiden Befehle der Karte.

use serde::Serialize;
use std::path::{Path, PathBuf};
use sternwarte451_core::charge::{
    self, ChargeSession, FetchReport, LocalFile, Summary, TrendPoint,
};
use sternwarte451_core::ovms;
use tauri::Manager;

/// Ladestand, bei dem der Zelltrend die Vektoren vergleicht.
const TREND_SOC: f32 = 80.0;

/// Ordner der Ladedateien im App-Datenverzeichnis.
fn ladung_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|d| d.join("ladung"))
        .map_err(|e| format!("kein App-Datenverzeichnis: {e}"))
}

fn marker_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.final"))
}

/// Lokale Dateien: Name, Groesse, geschlossen (E-Zeile) und Endfassung (Markerdatei
/// `<name>.final`, gilt nur ohne E-Zeile). Sortiert nach Name; ein fehlender Ordner ist leer.
fn local_index(dir: &Path) -> Vec<LocalFile> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<LocalFile> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_string();
            if !charge::valid_name(&name) {
                return None;
            }
            let bytes = std::fs::read(e.path()).ok()?;
            let text = String::from_utf8_lossy(&bytes);
            let parsed = charge::parse_session(&name, &text);
            let closed = parsed.closed.is_some();
            Some(LocalFile {
                final_copy: !closed && marker_path(dir, &name).exists(),
                clean: parsed.format == 1 && parsed.problems.is_empty() && text.ends_with('\n'),
                name,
                bytes: bytes.len() as u64,
                closed,
            })
        })
        .collect();
    files.sort_by(|a, b| a.name.cmp(&b.name));
    files
}

/// Schreibt die Datei und zwingt sie auf den Datentraeger, bevor sie umbenannt wird: nach einem
/// Absturz steht sonst unter dem Zielnamen eine leere oder halbe Datei, und die Karte loescht
/// ihr Original.
fn write_synced(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(path)?;
    f.write_all(data)?;
    f.sync_all()
}

/// Legt eine geholte Datei ab: erst `<name>.tmp`, dann umbenennen. Eine vorhandene lokale
/// Kopie wird nie durch einen kuerzeren Text ersetzt (offen oder geschlossen); dann bleibt
/// alles wie es ist. Die Markerdatei `<name>.final` steht nur bei Endfassung ohne E-Zeile.
fn store(dir: &Path, name: &str, text: &str, final_copy: bool) -> Result<(), String> {
    if !charge::valid_name(name) {
        return Err(format!("ungueltiger Dateiname: {name}"));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Ordner nicht anlegbar: {e}"))?;
    let target = dir.join(name);
    if let Ok(old) = std::fs::metadata(&target) {
        if old.len() > text.len() as u64 {
            return Ok(());
        }
    }
    let tmp = dir.join(format!("{name}.tmp"));
    write_synced(&tmp, text.as_bytes()).map_err(|e| format!("{name} nicht schreibbar: {e}"))?;
    if let Err(e) = std::fs::rename(&tmp, &target) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{name} nicht ablegbar: {e}"));
    }
    let marker = marker_path(dir, name);
    let closed = charge::parse_session(name, text).closed.is_some();
    if final_copy && !closed {
        std::fs::write(&marker, b"").map_err(|e| format!("Marker fuer {name}: {e}"))?;
    } else {
        let _ = std::fs::remove_file(&marker);
    }
    Ok(())
}

/// Ein Messpunkt der Ladekurve (kW als Betrag, angezeigter Ladestand).
#[derive(Serialize, Debug, PartialEq)]
pub struct SeriesPoint {
    pub t: i64,
    pub kw: Option<f32>,
    pub soc: Option<f32>,
}

/// Ein Zellvektor fuer die Diagramme: Ladestand des Vektors, Zellspannungen min, Mittel, max in mV.
#[derive(Serialize, Debug, PartialEq)]
pub struct CellPoint {
    pub t: i64,
    pub soc: Option<f32>,
    pub min: u16,
    pub mean: f32,
    pub max: u16,
}

/// Ein Ladevorgang fuer die Karte: Kennzahlen plus Zeitreihen und Luecken.
#[derive(Serialize, Debug, PartialEq)]
pub struct SessionOut {
    #[serde(flatten)]
    pub summary: Summary,
    pub series: Vec<SeriesPoint>,
    pub cells: Vec<CellPoint>,
    /// Luecken (Ende des Vorgaengers, Beginn), an denen die Linien getrennt werden.
    pub gaps: Vec<(i64, i64)>,
}

/// Antwort beider Befehle. `sessions` steht neueste zuerst.
#[derive(Serialize, Debug)]
pub struct ChargeOut {
    pub fetch: Option<FetchReport>,
    pub sessions: Vec<SessionOut>,
    pub trend: Vec<TrendPoint>,
    pub problems: Vec<String>,
}

fn session_out(s: &ChargeSession) -> SessionOut {
    SessionOut {
        summary: charge::summary(s),
        series: s
            .samples
            .iter()
            .map(|m| SeriesPoint {
                t: m.t,
                kw: m.kw.map(f32::abs),
                soc: m.soc,
            })
            .collect(),
        cells: s
            .vectors
            .iter()
            .filter(|v| !v.mv.is_empty())
            .map(|v| CellPoint {
                t: v.t,
                soc: charge::vector_soc(s, v),
                min: v.mv.iter().copied().min().unwrap_or(0),
                mean: v.mv.iter().map(|&x| f32::from(x)).sum::<f32>() / v.mv.len() as f32,
                max: v.mv.iter().copied().max().unwrap_or(0),
            })
            .collect(),
        gaps: s.gaps.clone(),
    }
}

/// Liest alle lokalen Dateien. Die Meldungen jeder Datei (mit Dateinamen davor) werden VOR
/// `merge` gesammelt, denn merge verwirft Vorgaenge ohne Messpunkte samt ihrer Meldungen;
/// eine Datei ohne lesbares Format ergibt eine eigene Zeile.
fn read_out(dir: &Path, fetch: Option<FetchReport>) -> ChargeOut {
    let mut problems = Vec::new();
    let mut parsed = Vec::new();
    for f in local_index(dir) {
        let text = std::fs::read(dir.join(&f.name))
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        let s = charge::parse_session(&f.name, &text);
        problems.extend(s.problems.iter().map(|p| format!("{}: {p}", f.name)));
        if s.format == 0 {
            problems.push(format!("{}: nichts lesbar", f.name));
        }
        parsed.push(s);
    }
    let merged = charge::merge(parsed);
    let trend = charge::cell_trend(&merged, TREND_SOC);
    let mut sessions: Vec<SessionOut> = merged.iter().map(session_out).collect();
    sessions.sort_by_key(|a| std::cmp::Reverse(a.summary.start));
    ChargeOut {
        fetch,
        sessions,
        trend,
        problems,
    }
}

/// Nur lokal, ohne OVMS (Start der Karte).
#[tauri::command(async)]
pub fn charge_sessions(app: tauri::AppHandle) -> Result<ChargeOut, String> {
    Ok(read_out(&ladung_dir(&app)?, None))
}

/// Eine SSH-Sitzung: Index, holen und aufraeumen, speichern, dann alles lokal lesen.
#[tauri::command(async)]
pub fn charge_fetch(
    app: tauri::AppHandle,
    host: String,
    password: String,
) -> Result<ChargeOut, String> {
    let dir = ladung_dir(&app)?;
    let cfg = ovms::OvmsConfig { host, password };
    let report = ovms::charge_fetch(&cfg, &local_index(&dir));
    fetch_into(&dir, report)
}

/// Speichert die geholten Dateien und liest danach alle lokalen.
fn fetch_into(dir: &Path, mut report: FetchReport) -> Result<ChargeOut, String> {
    for f in &report.fetched {
        if let Err(e) = store(dir, &f.name, &f.text, f.final_copy) {
            report.failed.push(e);
        }
    }
    Ok(read_out(dir, Some(report)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("sternwarte-ladung-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    const OPEN: &str = "K,1,1.1,type2,standard,12\nM,1796474400,41,47.5,351.8,6.0,-2.11,1.62,,,,,,,,,,,,15.15,charging\n";
    const LONGER: &str = "K,1,1.1,type2,standard,12\nM,1796474400,41,47.5,351.8,6.0,-2.11,1.62,,,,,,,,,,,,15.15,charging\nM,1796474460,42,47.9,352.0,6.0,-2.10,1.65,,,,,,,,,,,,15.15,charging\n";
    const CLOSED: &str = "K,1,1.1,type2,standard,12\nM,1796474400,41,47.5,351.8,6.0,-2.11,1.62,,,,,,,,,,,,15.15,charging\nE,1796474460,idle,pilot_off\n";
    const NAME: &str = "20261205-1051.csv";

    #[test]
    fn store_rejects_bad_names() {
        let dir = scratch("names");
        assert!(store(&dir, "../x.csv", OPEN, false).is_err());
        assert!(store(&dir, "x.csv", OPEN, false).is_err());
        assert!(store(&dir, "20261205-1051.csv.tmp", OPEN, false).is_err());
        assert!(local_index(&dir).is_empty());
    }

    #[test]
    fn store_leaves_no_tmp_and_writes_text() {
        let dir = scratch("tmp");
        store(&dir, NAME, OPEN, false).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join(NAME)).unwrap(), OPEN);
        assert!(!dir.join(format!("{NAME}.tmp")).exists());
    }

    #[test]
    fn store_never_replaces_with_shorter_text() {
        let dir = scratch("shorter");
        store(&dir, NAME, CLOSED, false).unwrap();
        store(&dir, NAME, OPEN, false).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join(NAME)).unwrap(), CLOSED);
        let d2 = scratch("shorter-open");
        store(&d2, NAME, LONGER, false).unwrap();
        store(&d2, NAME, OPEN, false).unwrap();
        assert_eq!(std::fs::read_to_string(d2.join(NAME)).unwrap(), LONGER);
        let longer_closed = format!("{LONGER}E,1796474520,idle,pilot_off\n");
        store(&d2, NAME, &longer_closed, false).unwrap();
        assert_eq!(
            std::fs::read_to_string(d2.join(NAME)).unwrap(),
            longer_closed
        );
    }

    #[test]
    fn local_index_knows_closed_and_size() {
        let dir = scratch("index");
        store(&dir, NAME, CLOSED, false).unwrap();
        store(&dir, "20261205-1113.csv", OPEN, false).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let idx = local_index(&dir);
        assert_eq!(idx.len(), 2);
        assert_eq!(idx[0].name, "20261205-1051.csv");
        assert!(idx[0].closed);
        assert_eq!(idx[0].bytes, CLOSED.len() as u64);
        assert!(!idx[1].closed);
        assert!(!idx[1].final_copy);
    }

    #[test]
    fn local_index_marks_copies_with_problems_as_not_clean() {
        let dir = scratch("clean");
        store(&dir, NAME, CLOSED, false).unwrap();
        let bad = format!("{CLOSED}M,1,2\n");
        store(&dir, "20261205-1113.csv", &bad, false).unwrap();
        let idx = local_index(&dir);
        assert!(idx[0].clean);
        assert!(!idx[1].clean && idx[1].closed);
    }

    #[test]
    fn local_index_marks_copy_without_trailing_newline_as_not_clean() {
        let dir = scratch("cleannl");
        store(&dir, NAME, CLOSED, false).unwrap();
        let cut = CLOSED.trim_end_matches('\n');
        store(&dir, "20261205-1113.csv", cut, false).unwrap();
        let idx = local_index(&dir);
        assert!(idx[0].clean);
        assert!(!idx[1].clean);
    }

    #[test]
    fn final_marker_roundtrip() {
        let dir = scratch("final");
        store(&dir, NAME, OPEN, true).unwrap();
        assert!(dir.join(format!("{NAME}.final")).exists());
        assert!(local_index(&dir)[0].final_copy);
        // Eine geschlossene Fassung loescht den Marker, kein final_copy mehr.
        store(&dir, NAME, CLOSED, true).unwrap();
        assert!(!dir.join(format!("{NAME}.final")).exists());
        assert!(!local_index(&dir)[0].final_copy);
        // Geschlossen mit final_copy true schreibt keinen Marker.
        let d2 = scratch("final2");
        store(&d2, NAME, CLOSED, true).unwrap();
        assert!(!d2.join(format!("{NAME}.final")).exists());
    }

    #[test]
    fn read_out_orders_newest_first_and_reports_problems() {
        let dir = scratch("out");
        store(&dir, NAME, OPEN, false).unwrap();
        store(
            &dir,
            "20261206-0800.csv",
            &LONGER.replace("1796474", "1796560"),
            false,
        )
        .unwrap();
        std::fs::write(dir.join("20261207-0800.csv"), "Muell\n").unwrap();
        let out = read_out(&dir, None);
        assert!(out.fetch.is_none());
        assert_eq!(out.sessions.len(), 2);
        assert!(out.sessions[0].summary.start > out.sessions[1].summary.start);
        assert_eq!(out.sessions[0].series.len(), 2);
        assert_eq!(out.sessions[0].series[0].kw, Some(2.11));
        assert!(out
            .problems
            .iter()
            .any(|p| p.starts_with("20261207-0800.csv: ")));
        let json = serde_json::to_value(&out.sessions[0]).unwrap();
        assert!(json.get("gaps").is_some() && json.get("start").is_some());
    }

    #[test]
    fn fetch_into_stores_and_returns_report() {
        let dir = scratch("fetch");
        let report = FetchReport {
            available: true,
            listed: 1,
            removed: vec![],
            fetched: vec![charge::FetchedFile {
                name: NAME.into(),
                text: OPEN.into(),
                final_copy: true,
            }],
            failed: vec![],
            mismatch: vec![],
            more: false,
            note: None,
        };
        let out = fetch_into(&dir, report).unwrap();
        assert_eq!(out.sessions.len(), 1);
        assert!(out.fetch.unwrap().failed.is_empty());
        assert!(local_index(&dir)[0].final_copy);
    }
}
