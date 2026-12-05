//! Befund vor dem Loeschen: eine JSON-Datei je Loeschvorgang im App-Datenverzeichnis
//! (`befunde/<Zeitstempel>_<Geraet>.json`). Ohne gespeicherten Befund loescht die App nicht.

use std::io::Write;
use std::path::{Path, PathBuf};

/// Tage seit dem 1.1.1970 als (Jahr, Monat, Tag) im gregorianischen Kalender
/// (Algorithmus "civil_from_days" von Howard Hinnant), ohne Zusatz-Crate.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Unix-Sekunden als UTC: ISO-Text fuer den Inhalt ("2026-09-26T08:39:14Z") und der Teil
/// fuer den Dateinamen ("2026-09-26_08-39-14", ohne Doppelpunkte).
pub fn utc_stamp(secs: u64) -> (String, String) {
    let secs = secs as i64;
    let (y, mo, d) = civil_from_days(secs.div_euclid(86_400));
    let t = secs.rem_euclid(86_400);
    let (h, mi, s) = (t / 3600, t % 3600 / 60, t % 60);
    (
        format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z"),
        format!("{y:04}-{mo:02}-{d:02}_{h:02}-{mi:02}-{s:02}"),
    )
}

/// Geraetename als Teil eines Dateinamens: Buchstaben (auch Umlaute) und Ziffern bleiben,
/// alles andere trennt mit genau einem Unterstrich. Nie leer, nie ein Pfad.
pub fn file_part(name: &str) -> String {
    let mapped: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    let parts: Vec<&str> = mapped.split('_').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        "Steuergeraet".to_string()
    } else {
        parts.join("_")
    }
}

/// Speichert `json` als `<dir>/<stamp>_<Geraet>.json` und legt `dir` bei Bedarf an. Eine
/// vorhandene Datei wird nie ueberschrieben (dann "_2", "_3" ...). Liefert den Pfad; jeder
/// Fehler (Ordner, Schreiben) ist ein Err, ein halb geschriebener Befund wird entfernt.
pub fn save(dir: &Path, stamp: &str, device: &str, json: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Ordner {} nicht anlegbar: {e}", dir.display()))?;
    let part = file_part(device);
    for n in 1..=99 {
        let name = match n {
            1 => format!("{stamp}_{part}.json"),
            _ => format!("{stamp}_{part}_{n}.json"),
        };
        let path = dir.join(name);
        let mut f = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("{} nicht anlegbar: {e}", path.display())),
        };
        return match f.write_all(json.as_bytes()).and_then(|()| f.sync_all()) {
            Ok(()) => Ok(path),
            Err(e) => {
                let _ = std::fs::remove_file(&path);
                Err(format!("{} nicht schreibbar: {e}", path.display()))
            }
        };
    }
    Err(format!("zu viele Befunde mit dem Namen {stamp}_{part}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_stamp_iso_and_file_part() {
        assert_eq!(
            utc_stamp(0),
            ("1970-01-01T00:00:00Z".into(), "1970-01-01_00-00-00".into())
        );
        // Zeitstempel aus dem RDKS-Mitschnitt vom 26.09.2026.
        assert_eq!(
            utc_stamp(1_790_411_954),
            ("2026-09-26T08:39:14Z".into(), "2026-09-26_08-39-14".into())
        );
        // Schalttag und Jahrhundertregel.
        assert_eq!(utc_stamp(1_835_395_199).0, "2028-02-28T23:59:59Z");
        assert_eq!(utc_stamp(1_835_395_200).0, "2028-02-29T00:00:00Z");
        assert_eq!(utc_stamp(1_835_481_599).0, "2028-02-29T23:59:59Z");
        assert_eq!(utc_stamp(951_868_800).0, "2000-03-01T00:00:00Z");
    }

    #[test]
    fn file_part_keeps_letters_and_digits_only() {
        assert_eq!(file_part("ESP / ABS"), "ESP_ABS");
        assert_eq!(
            file_part("Reifendruckkontrolle (RDKS)"),
            "Reifendruckkontrolle_RDKS"
        );
        assert_eq!(
            file_part("Airbag / Rückhaltesysteme (sehr wahrscheinlich)"),
            "Airbag_Rückhaltesysteme_sehr_wahrscheinlich"
        );
        // Kein Weg aus dem Ordner heraus, nie leer.
        assert_eq!(file_part("../../etc/x"), "etc_x");
        assert_eq!(file_part(" / "), "Steuergeraet");
    }

    /// Eigener, leerer Ordner je Test im Temp-Verzeichnis.
    fn scratch(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("sternwarte-befund-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn save_creates_folder_and_never_overwrites() {
        let dir = scratch("neu").join("befunde");
        let a = save(&dir, "2026-09-26_08-39-14", "ESP / ABS", "{\"a\":1}").expect("gespeichert");
        assert_eq!(a, dir.join("2026-09-26_08-39-14_ESP_ABS.json"));
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "{\"a\":1}");
        // Gleiche Sekunde, gleiches Geraet: zweite Datei, die erste bleibt.
        let b = save(&dir, "2026-09-26_08-39-14", "ESP / ABS", "{\"b\":2}").expect("gespeichert");
        assert_eq!(b, dir.join("2026-09-26_08-39-14_ESP_ABS_2.json"));
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "{\"a\":1}");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn save_reports_failure() {
        // Wo der Ordner hin soll, liegt eine Datei: kein Befund, klare Meldung.
        let base = scratch("blockiert");
        std::fs::create_dir_all(&base).unwrap();
        let blocker = base.join("befunde");
        std::fs::write(&blocker, "keine Ordner").unwrap();
        let err = save(&blocker, "2026-09-26_08-39-14", "SAM", "{}").unwrap_err();
        assert!(!err.is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }
}
