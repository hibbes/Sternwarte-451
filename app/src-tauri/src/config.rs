use serde::{Deserialize, Serialize};
use tauri::Manager;

#[derive(Serialize, Deserialize, Clone)]
pub struct ConnCfg {
    pub host: String,
    pub password: String,
}

fn cfg_path(app: &tauri::AppHandle) -> std::path::PathBuf {
    app.path()
        .app_config_dir()
        .expect("config dir")
        .join("conn.json")
}

#[tauri::command]
pub fn load_config(app: tauri::AppHandle) -> Option<ConnCfg> {
    std::fs::read_to_string(cfg_path(&app))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
}

#[tauri::command]
pub fn save_config(app: tauri::AppHandle, host: String, password: String) -> Result<(), String> {
    let p = cfg_path(&app);
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string(&ConnCfg { host, password }).map_err(|e| e.to_string())?;
    std::fs::write(&p, json).map_err(|e| e.to_string())
}

/// Einmaliger Starthinweis (Sicherheitsrunde S6): die bestaetigte Hinweisversion steht in
/// einer eigenen Datei neben conn.json, damit conn.json nur Host und Passwort enthaelt.
const NOTICE_FILE: &str = "notice.json";

#[derive(Serialize, Deserialize)]
struct NoticeSeen {
    notice_version: u32,
}

/// Bestaetigte Hinweisversion im Ordner `dir`; 0, wenn nie bestaetigt oder unlesbar (dann
/// erscheint der Hinweis lieber einmal zu oft).
fn read_notice_version(dir: &std::path::Path) -> u32 {
    std::fs::read_to_string(dir.join(NOTICE_FILE))
        .ok()
        .and_then(|s| serde_json::from_str::<NoticeSeen>(&s).ok())
        .map_or(0, |n| n.notice_version)
}

fn write_notice_version(dir: &std::path::Path, version: u32) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string(&NoticeSeen {
        notice_version: version,
    })
    .map_err(|e| e.to_string())?;
    std::fs::write(dir.join(NOTICE_FILE), json).map_err(|e| e.to_string())
}

fn cfg_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    app.path().app_config_dir().map_err(|e| e.to_string())
}

/// Version des Starthinweises, die zuletzt mit "Verstanden" bestaetigt wurde (0: nie).
#[tauri::command]
pub fn load_notice(app: tauri::AppHandle) -> u32 {
    cfg_dir(&app).map_or(0, |d| read_notice_version(&d))
}

/// Merkt sich nach "Verstanden" die Version des Starthinweises.
#[tauri::command]
pub fn save_notice(app: tauri::AppHandle, version: u32) -> Result<(), String> {
    write_notice_version(&cfg_dir(&app)?, version)
}

/// "Beenden" im Starthinweis: schliesst die App, bevor sie das OVMS anspricht.
#[tauri::command]
pub fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

/// Das eigene Auto (Einstellungen, Abschnitt "Dein smart"): Farben der Zeichnung in der
/// Ladeanzeige. Eigene Datei vehicle.json neben conn.json, damit conn.json nur Host und
/// Passwort enthaelt.
const VEHICLE_FILE: &str = "vehicle.json";

/// Farben als "#rrggbb" (klein geschrieben), `cabrio`: Stoffverdeck statt Glasdach.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct VehicleCfg {
    pub tridion: String,
    pub body: String,
    pub cabrio: bool,
}

/// Voreinstellung ist Mareks Auto: Tridion silber, Karosserie schwarz, Cabrio. Dieselben
/// Werte stehen in src/lib/vehicle.ts und theme.css (vehicle.test.mjs prueft das).
impl Default for VehicleCfg {
    fn default() -> Self {
        VehicleCfg {
            tridion: "#b9bec5".into(),
            body: "#16171a".into(),
            cabrio: true,
        }
    }
}

/// "#rrggbb" mit genau sechs Hexziffern; sonst nichts (die Farbe landet als CSS-Wert in der
/// Oberflaeche).
fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

impl VehicleCfg {
    fn is_valid(&self) -> bool {
        is_hex_color(&self.tridion) && is_hex_color(&self.body)
    }
}

/// Das eigene Auto aus `dir`; die Voreinstellung, wenn nie gespeichert, unlesbar oder mit
/// einer ungueltigen Farbe.
fn read_vehicle(dir: &std::path::Path) -> VehicleCfg {
    std::fs::read_to_string(dir.join(VEHICLE_FILE))
        .ok()
        .and_then(|s| serde_json::from_str::<VehicleCfg>(&s).ok())
        .filter(VehicleCfg::is_valid)
        .unwrap_or_default()
}

/// Speichert das eigene Auto; ungueltige Farben lehnt es ab, ohne die Datei anzufassen.
fn write_vehicle(dir: &std::path::Path, v: &VehicleCfg) -> Result<(), String> {
    if !v.is_valid() {
        return Err(format!(
            "Ungültige Farbe (erwartet #rrggbb): Tridion {}, Karosserie {}",
            v.tridion, v.body
        ));
    }
    let v = VehicleCfg {
        tridion: v.tridion.to_ascii_lowercase(),
        body: v.body.to_ascii_lowercase(),
        cabrio: v.cabrio,
    };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string(&v).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(VEHICLE_FILE), json).map_err(|e| e.to_string())
}

/// Das eigene Auto (Voreinstellung, wenn der Ordner oder die Datei nicht lesbar ist).
#[tauri::command]
pub fn load_vehicle(app: tauri::AppHandle) -> VehicleCfg {
    cfg_dir(&app).map_or_else(|_| VehicleCfg::default(), |d| read_vehicle(&d))
}

/// Merkt sich das eigene Auto aus dem Einstellungsdialog.
#[tauri::command]
pub fn save_vehicle(app: tauri::AppHandle, vehicle: VehicleCfg) -> Result<(), String> {
    write_vehicle(&cfg_dir(&app)?, &vehicle)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eigener, leerer Ordner je Test im Temp-Verzeichnis.
    fn scratch(name: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("sternwarte-notice-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn notice_never_seen_is_version_zero() {
        let d = scratch("leer");
        assert_eq!(read_notice_version(&d), 0);
    }

    #[test]
    fn notice_version_is_kept_next_to_conn_json_but_not_in_it() {
        let d = scratch("gespeichert");
        std::fs::create_dir_all(&d).unwrap();
        let conn = r#"{"host":"h","password":"p"}"#;
        std::fs::write(d.join("conn.json"), conn).unwrap();
        write_notice_version(&d, 1).expect("gespeichert");
        assert_eq!(read_notice_version(&d), 1);
        // Eigene Datei; conn.json bleibt, wie sie war (nur Host und Passwort).
        assert_eq!(std::fs::read_to_string(d.join("conn.json")).unwrap(), conn);
        let saved = std::fs::read_to_string(d.join("notice.json")).unwrap();
        assert_eq!(saved, r#"{"notice_version":1}"#);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn notice_write_creates_the_folder() {
        let d = scratch("neu").join("unter");
        write_notice_version(&d, 2).expect("gespeichert");
        assert_eq!(read_notice_version(&d), 2);
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    #[test]
    fn unreadable_notice_file_counts_as_never_seen() {
        let d = scratch("kaputt");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("notice.json"), "kein json").unwrap();
        assert_eq!(read_notice_version(&d), 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Mareks Auto: Tridion silber, Karosserie schwarz, Cabrio.
    fn marek() -> VehicleCfg {
        VehicleCfg {
            tridion: "#b9bec5".into(),
            body: "#16171a".into(),
            cabrio: true,
        }
    }

    #[test]
    fn vehicle_never_saved_is_mareks_car() {
        let d = scratch("fz-leer");
        assert_eq!(read_vehicle(&d), marek());
    }

    #[test]
    fn vehicle_is_kept_in_its_own_file_not_in_conn_json() {
        let d = scratch("fz-gespeichert");
        std::fs::create_dir_all(&d).unwrap();
        let conn = r#"{"host":"h","password":"p"}"#;
        std::fs::write(d.join("conn.json"), conn).unwrap();
        let rot = VehicleCfg {
            tridion: "#2b2b2e".into(),
            body: "#c8102e".into(),
            cabrio: false,
        };
        write_vehicle(&d, &rot).expect("gespeichert");
        assert_eq!(read_vehicle(&d), rot);
        assert_eq!(std::fs::read_to_string(d.join("conn.json")).unwrap(), conn);
        let saved = std::fs::read_to_string(d.join("vehicle.json")).unwrap();
        assert_eq!(
            saved,
            r##"{"tridion":"#2b2b2e","body":"#c8102e","cabrio":false}"##
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn vehicle_write_creates_the_folder() {
        let d = scratch("fz-neu").join("unter");
        write_vehicle(&d, &marek()).expect("gespeichert");
        assert_eq!(read_vehicle(&d), marek());
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    #[test]
    fn unreadable_vehicle_file_gives_mareks_car() {
        let d = scratch("fz-kaputt");
        std::fs::create_dir_all(&d).unwrap();
        for bad in [
            "kein json",
            r##"{"tridion":"silber","body":"#16171a","cabrio":true}"##,
            r##"{"tridion":"#b9bec5","body":"#16171","cabrio":false}"##,
            r##"{"tridion":"#b9bec5","body":"#c8102e"}"##,
            r##"{"tridion":"#b9bec5","body":"url(#x)","cabrio":false}"##,
        ] {
            std::fs::write(d.join("vehicle.json"), bad).unwrap();
            assert_eq!(read_vehicle(&d), marek(), "{bad}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn vehicle_with_invalid_color_is_not_saved() {
        let d = scratch("fz-ungueltig");
        let bad = VehicleCfg {
            tridion: "#b9bec5".into(),
            body: "red".into(),
            cabrio: true,
        };
        assert!(write_vehicle(&d, &bad).is_err());
        assert!(!d.join("vehicle.json").exists());
    }

    #[test]
    fn vehicle_colors_are_stored_lower_case() {
        let d = scratch("fz-gross");
        let v = VehicleCfg {
            tridion: "#B9BEC5".into(),
            body: "#C8102E".into(),
            cabrio: true,
        };
        write_vehicle(&d, &v).expect("gespeichert");
        assert_eq!(read_vehicle(&d).body, "#c8102e");
        assert_eq!(read_vehicle(&d).tridion, "#b9bec5");
        let _ = std::fs::remove_dir_all(&d);
    }
}
