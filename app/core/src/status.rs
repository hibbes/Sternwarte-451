//! Fahrzeugstatus fuer das Dashboard und den Verbindungstest (Sitzung in ovms.rs,
//! status_with): Ladestand, SOH, Gesamtkilometer und Frische aus sechs Metriken, die das
//! OVMS ohnehin vorhaelt, dazu die Einordnung gescheiterter SSH-Sitzungen. Reine Logik,
//! kein SSH.

use crate::cells::{freshness, number, yes_no};

/// Anzeige-SOC in %.
pub const SOC: &str = "v.b.soc";
/// Echter SOC des BMS in %.
pub const REAL_SOC: &str = "xse.v.b.real.soc";
/// Gesundheit in %, vom OVMS aus der schwaechsten Zelle geschaetzt (siehe cells.rs).
pub const SOH: &str = "v.b.soh";
/// Gesamtkilometer, in der Einheit der Benutzereinstellung des OVMS ("km" oder "M").
pub const ODOMETER: &str = "v.p.odometer";
/// Zuendung und Laden ("yes"/"no"): wach oder letzter bekannter Stand.
pub const IGNITION: &str = "v.e.on";
pub const CHARGING: &str = "v.c.charging";

/// Alle Metriken der Status-Sitzung, in der Reihenfolge der Befehle (ovms::STATUS_COMMANDS).
pub const STATUS_METRICS: [&str; 6] = [SOC, REAL_SOC, SOH, ODOMETER, IGNITION, CHARGING];

const PERCENT: &str = "%";
const KM: &str = "km";
/// Meilen, wie das OVMS sie anhaengt ("M"), und die uebliche Abkuerzung.
const MILES: [&str; 2] = ["M", "mi"];
const KM_PER_MILE: f64 = 1.609_344;

/// Warum das OVMS nicht erreichbar war.
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnErrorKind {
    /// Der Name des OVMS liess sich nicht aufloesen (etwa ein .local-Name ohne mDNS).
    NameNotResolved,
    /// Keine Verbindung: Zeitueberschreitung beim Verbinden, kein Weg, abgewiesen.
    Unreachable,
    /// Passwort falsch.
    AuthFailed,
    /// Die App hat die Sitzung nach ihrer Zeitgrenze abgebrochen.
    Timeout,
    /// sshpass oder ssh ist nicht installiert.
    SshMissing,
    /// Sonst, auch ein geaenderter Host-Schluessel (die Warnzeile von ssh steht im detail).
    Other,
}

/// Grund einer gescheiterten Sitzung. `detail` ist die erste Fehlerzeile (das Passwort
/// geht ueber die Umgebung an sshpass und steht nie darin).
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ConnError {
    pub kind: ConnErrorKind,
    pub detail: String,
}

impl ConnError {
    pub fn new(kind: ConnErrorKind, detail: impl Into<String>) -> Self {
        ConnError {
            kind,
            detail: detail.into(),
        }
    }
}

/// Fahrzeugstatus aus EINER Sitzung. Werte None heisst "kein Wert".
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct StatusReport {
    /// Die Sitzung lief und lieferte mindestens eine der erwarteten Metrikzeilen.
    pub reachable: bool,
    /// Grund, nur wenn reachable = false.
    pub error: Option<ConnError>,
    /// Anzeige-SOC in % (v.b.soc).
    pub soc: Option<f32>,
    /// Echter SOC in % (xse.v.b.real.soc).
    pub real_soc: Option<f32>,
    /// Gesundheit in %, Schaetzung des BMS aus der schwaechsten Zelle (v.b.soh).
    pub soh: Option<f32>,
    /// Gesamtkilometer in km (v.p.odometer), Meilen umgerechnet, auf 0,1 km gerundet.
    pub odometer_km: Option<f32>,
    /// true: Zuendung oder Laden an, die Werte sind aktuell. false: beide lesbaren
    /// Schalter "no", die Werte sind der letzte bekannte Stand. None: nicht feststellbar.
    pub live: Option<bool>,
}

impl StatusReport {
    /// Keine verwertbare Antwort vom OVMS.
    pub fn unreachable(error: ConnError) -> Self {
        StatusReport {
            reachable: false,
            error: Some(error),
            soc: None,
            real_soc: None,
            soh: None,
            odometer_km: None,
            live: None,
        }
    }
}

/// Gesamtkilometer aus v.p.odometer ("12345km", bei Meilen-Einstellung "7671M"). Ohne
/// Einheit gilt km (Grundeinheit der Metrik). Eine andere Einheit, Text und Werte bis 0
/// (noch kein Stand) ergeben None.
fn odometer_km(val: &str) -> Option<f32> {
    let km = number(val, KM).or_else(|| {
        MILES
            .iter()
            .find_map(|unit| number(val, unit).map(|mi| mi * KM_PER_MILE))
    })?;
    (km > 0.0).then(|| ((km * 10.0).round() / 10.0) as f32)
}

/// Status aus den Metriken einer Sitzung. `metric` liefert den Wert einer Metrik nach
/// Namen (Some("") ohne Wert, None ohne Zeile). None, wenn keine einzige der erwarteten
/// Zeilen da ist: dann hat das OVMS nicht geantwortet (Grund: session_error). Nur bekannte
/// Metriken werden gelesen, und nur als Zahl oder Schalter.
pub fn status_report<'a, F>(metric: F) -> Option<StatusReport>
where
    F: Fn(&str) -> Option<&'a str>,
{
    if STATUS_METRICS.iter().all(|m| metric(m).is_none()) {
        return None;
    }
    let percent = |name: &str| {
        metric(name)
            .and_then(|v| number(v, PERCENT))
            .map(|v| v as f32)
    };
    Some(StatusReport {
        reachable: true,
        error: None,
        soc: percent(SOC),
        real_soc: percent(REAL_SOC),
        soh: percent(SOH),
        odometer_km: metric(ODOMETER).and_then(odometer_km),
        live: freshness(&[yes_no(metric(IGNITION)), yes_no(metric(CHARGING))]),
    })
}

/// Erkennungsmerkmale der SSH-Fehlermeldungen (klein geschrieben), je Art. Die Beispiele
/// vom 23.10.2026 stehen in den Tests; dazu die Fassungen von macOS und musl.
const PATTERNS: [(ConnErrorKind, &[&str]); 4] = [
    (
        ConnErrorKind::NameNotResolved,
        &[
            "could not resolve hostname",
            "name or service not known",
            "temporary failure in name resolution",
            "nodename nor servname provided",
            "no address associated with hostname",
            "name does not resolve",
        ],
    ),
    (ConnErrorKind::AuthFailed, &["permission denied"]),
    (
        ConnErrorKind::Unreachable,
        &[
            "connection timed out",
            "operation timed out",
            "no route to host",
            "connection refused",
            "network is unreachable",
            "host is down",
            // ssh gibt nach drei unbeantworteten Keepalives auf (ServerAliveCountMax).
            "not responding",
        ],
    ),
    // sshpass findet ssh nicht: "SSHPASS: Failed to run command: No such file or directory".
    (ConnErrorKind::SshMissing, &["failed to run command"]),
];

/// Merkmale eines geaenderten oder abgelehnten Host-Schluessels (klein geschrieben). Mit
/// StrictHostKeyChecking=no (ovms.rs) schaltet ssh bei geaendertem Schluessel die
/// Passwortanmeldung ab ("... is disabled to avoid man-in-the-middle attacks.") und endet
/// mit "Permission denied (password).". Das ist kein falsches Passwort: Werksreset, neues
/// Modul oder ein anderes Geraet unter dem Namen.
const HOST_KEY_MARKS: [&str; 3] = [
    "remote host identification has changed",
    "to avoid man-in-the-middle",
    "host key verification failed",
];

/// Art einer einzelnen Zeile, None ohne bekanntes Merkmal.
fn kind_of(line: &str) -> Option<ConnErrorKind> {
    let lower = line.to_lowercase();
    PATTERNS
        .iter()
        .find(|(_, marks)| marks.iter().any(|m| lower.contains(m)))
        .map(|(kind, _)| *kind)
}

/// Zeile ohne Rahmen: Leerraum und das "@" des Warnkastens von ssh.
fn unframed(line: &str) -> &str {
    line.trim_matches(|c: char| c == '@' || c.is_whitespace())
}

/// Bekannte Ursache in der Ausgabe einer Sitzung: die erste Zeile mit einem Merkmal aus
/// PATTERNS, samt dieser Zeile als `detail`. None ohne solche Zeile. Steht irgendwo ein
/// Merkmal aus HOST_KEY_MARKS, zaehlt zuerst dieses (Other, die Warnzeile als `detail`):
/// das "Permission denied" danach ist dann keine Ablehnung des Passworts.
pub fn classify(text: &str) -> Option<ConnError> {
    let host_key = text.lines().map(unframed).find(|line| {
        let lower = line.to_lowercase();
        HOST_KEY_MARKS.iter().any(|m| lower.contains(m))
    });
    if let Some(line) = host_key {
        return Some(ConnError::new(ConnErrorKind::Other, line));
    }
    text.lines()
        .map(str::trim)
        .find_map(|line| kind_of(line).map(|kind| ConnError::new(kind, line)))
}

/// Zeile, die zur OVMS-Konsole gehoert oder nur ein Hinweis ist: Begruessung, Prompt mit
/// Echo, "exit", "logout" und die Warnung von ssh zu einem neu gemerkten Host.
fn is_chatter(line: &str) -> bool {
    const PREFIXES: [&str; 7] = [
        "OVMS#",
        "OVMS>",
        "Welcome to the Open Vehicle Monitoring System",
        "Firmware:",
        "Hardware:",
        "metrics list",
        "Warning:",
    ];
    PREFIXES.iter().any(|p| line.starts_with(p)) || ["exit", "logout"].contains(&line)
}

/// Grund einer Sitzung ohne eine einzige erwartete Zeile: bekannte Ursache (classify),
/// sonst Other mit der ersten Zeile, die keine Konsolenausgabe ist.
pub fn session_error(text: &str) -> ConnError {
    if let Some(e) = classify(text) {
        return e;
    }
    let first = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !is_chatter(l));
    let detail = match first {
        Some(line) => line,
        None if text.trim().is_empty() => "Keine Ausgabe vom OVMS.",
        None => "Keine erwartete Antwort vom OVMS.",
    };
    ConnError::new(ConnErrorKind::Other, detail)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<&'a str> {
        move |name| pairs.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
    }
    fn report(pairs: &[(&str, &str)]) -> Option<StatusReport> {
        status_report(lookup(pairs))
    }

    #[test]
    fn odometer_in_km_and_miles() {
        assert_eq!(odometer_km("12345km"), Some(12345.0));
        assert_eq!(odometer_km(" 12345 km "), Some(12345.0));
        // Ohne Einheit: Grundeinheit km.
        assert_eq!(odometer_km("12345"), Some(12345.0));
        assert_eq!(odometer_km("12345.67km"), Some(12345.7));
        // Meilen: "M" wie im OVMS, "mi" als Abkuerzung; 1 mi = 1,609344 km.
        assert_eq!(odometer_km("1000M"), Some(1609.3));
        assert_eq!(odometer_km("1000mi"), Some(1609.3));
        assert_eq!(odometer_km("7671M"), Some(12345.3));
        assert_eq!(odometer_km("0.5M"), Some(0.8));
    }
    #[test]
    fn odometer_rejects_unknown_units_text_and_zero() {
        // Meter ("m") und Fuss sind keine Kilometerstaende, Gross-/Kleinschreibung zaehlt.
        for t in [
            "12345m", "12345ft", "12345KM", "", "yes", "abc", "-5km", "0km", "0M",
        ] {
            assert_eq!(odometer_km(t), None, "{t:?}");
        }
    }
    #[test]
    fn report_reads_the_six_metrics() {
        let r = report(&[
            (SOC, "100%"),
            (REAL_SOC, "98.3%"),
            (SOH, "95.1175%"),
            (ODOMETER, "12345km"),
            (IGNITION, "no"),
            (CHARGING, "no"),
        ])
        .expect("erreichbar");
        assert_eq!(
            r,
            StatusReport {
                reachable: true,
                error: None,
                soc: Some(100.0),
                real_soc: Some(98.3),
                soh: Some(95.1175),
                odometer_km: Some(12345.0),
                live: Some(false),
            }
        );
    }
    #[test]
    fn report_live_from_ignition_or_charging() {
        let live = |on: &str, charging: &str| {
            let mut pairs = vec![(SOC, "50%")];
            for (name, v) in [(IGNITION, on), (CHARGING, charging)] {
                if v != "-" {
                    pairs.push((name, v));
                }
            }
            report(&pairs).expect("erreichbar").live
        };
        // "-": Zeile fehlt, "": Metrik ohne Wert.
        assert_eq!(live("yes", "no"), Some(true));
        assert_eq!(live("no", "yes"), Some(true), "Laden");
        assert_eq!(live("no", "no"), Some(false));
        assert_eq!(live("no", "-"), Some(false));
        assert_eq!(live("", "no"), Some(false));
        assert_eq!(live("-", "-"), None);
        assert_eq!(live("", ""), None);
        assert_eq!(live("on", "1"), None);
    }
    #[test]
    fn report_empty_metrics_are_reachable_without_values() {
        // Zeilen ohne Wert (etwa nach einem Neustart des OVMS): es hat geantwortet, kennt
        // aber noch nichts. Erreichbar, und kein Wert wird erfunden.
        let pairs: Vec<(&str, &str)> = STATUS_METRICS.iter().map(|m| (*m, "")).collect();
        let r = report(&pairs).expect("erreichbar");
        assert!(r.reachable);
        assert_eq!(r.error, None);
        assert_eq!(
            (r.soc, r.real_soc, r.soh, r.odometer_km, r.live),
            (None, None, None, None, None)
        );
        // Eine einzige erwartete Zeile reicht.
        assert!(report(&[(CHARGING, "")]).is_some());
    }
    #[test]
    fn report_without_any_expected_line_is_none() {
        assert_eq!(report(&[]), None);
        assert_eq!(report(&[("v.b.c.voltage", "4.1V")]), None);
    }
    #[test]
    fn report_numbers_need_the_percent_unit_or_none() {
        let r = report(&[(SOC, "98.5"), (REAL_SOC, "97.1°C"), (SOH, "x%")]).expect("erreichbar");
        assert_eq!((r.soc, r.real_soc, r.soh), (Some(98.5), None, None));
    }

    /// Beispieltexte der Spezifikation (Vorfall vom 23.10.2026, ssh mit seinem ueblichen
    /// Vorspann) und von sshpass 1.10, je mit ihrer Art. Der Hostname ist ein Platzhalter.
    const EXAMPLES: [(&str, ConnErrorKind); 9] = [
        (
            "ssh: Could not resolve hostname ovms.local: Name or service not known",
            ConnErrorKind::NameNotResolved,
        ),
        (
            "ssh: Could not resolve hostname ovms.local: Temporary failure in name resolution",
            ConnErrorKind::NameNotResolved,
        ),
        (
            "Permission denied, please try again.",
            ConnErrorKind::AuthFailed,
        ),
        (
            "ssh: connect to host ovms.local port 22: Connection timed out",
            ConnErrorKind::Unreachable,
        ),
        (
            "ssh: connect to host ovms.local port 22: No route to host",
            ConnErrorKind::Unreachable,
        ),
        (
            "ssh: connect to host ovms.local port 22: Connection refused",
            ConnErrorKind::Unreachable,
        ),
        (
            "ssh: connect to host ovms.local port 22: Network is unreachable",
            ConnErrorKind::Unreachable,
        ),
        (
            "SSHPASS: Failed to run command: No such file or directory",
            ConnErrorKind::SshMissing,
        ),
        ("Host key verification failed.", ConnErrorKind::Other),
    ];

    #[test]
    fn classify_each_example() {
        for (text, kind) in EXAMPLES {
            let e = session_error(&format!("{text}\r\n"));
            assert_eq!(e, ConnError::new(kind, text), "{text}");
            assert_eq!(classify(text).map(|e| e.kind), Some(kind), "{text}");
        }
    }
    #[test]
    fn classify_without_known_mark_is_none() {
        assert_eq!(
            classify("kex_exchange_identification: Connection closed by remote host"),
            None
        );
        assert_eq!(classify(""), None);
    }
    /// Ausgabe von OpenSSH bei geaendertem Host-Schluessel und StrictHostKeyChecking=no
    /// (Platzhalter fuer Host, Pfad und Fingerabdruck).
    const HOST_KEY_CHANGED: &str = "\
@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@\r
@    WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!     @\r
@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@\r
IT IS POSSIBLE THAT SOMEONE IS DOING SOMETHING NASTY!\r
Someone could be eavesdropping on you right now (man-in-the-middle attack)!\r
It is also possible that a host key has just been changed.\r
The fingerprint for the RSA key sent by the remote host is\r
SHA256:xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx.\r
Please contact your system administrator.\r
Add correct host key in /home/nutzer/.ssh/known_hosts to get rid of this message.\r
Offending RSA key in /home/nutzer/.ssh/known_hosts:3\r
  remove with:\r
  ssh-keygen -f '/home/nutzer/.ssh/known_hosts' -R 'ovms.local'\r
Password authentication is disabled to avoid man-in-the-middle attacks.\r
Keyboard-interactive authentication is disabled to avoid man-in-the-middle attacks.\r
UpdateHostkeys is disabled because the host key is not trusted.\r
ovms.local: Permission denied (password).\r
";
    #[test]
    fn changed_host_key_is_not_a_wrong_password() {
        // Am Ende steht "Permission denied (password).", der Grund ist aber der geaenderte
        // Schluessel: Other mit der Warnzeile ohne Rahmen, nie AuthFailed.
        let warning = "WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!";
        assert_eq!(
            classify(HOST_KEY_CHANGED),
            Some(ConnError::new(ConnErrorKind::Other, warning))
        );
        assert_eq!(
            session_error(HOST_KEY_CHANGED),
            ConnError::new(ConnErrorKind::Other, warning)
        );
        // Ohne den Warnkasten (andere Fassung von ssh) zaehlt die Zeile zur Passwortsperre.
        let tail = HOST_KEY_CHANGED
            .lines()
            .skip_while(|l| !l.starts_with("Password authentication"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            classify(&tail),
            Some(ConnError::new(
                ConnErrorKind::Other,
                "Password authentication is disabled to avoid man-in-the-middle attacks."
            ))
        );
        // Ein falsches Passwort bleibt AuthFailed.
        assert_eq!(
            classify("ovms.local: Permission denied (password).").map(|e| e.kind),
            Some(ConnErrorKind::AuthFailed)
        );
    }
    #[test]
    fn classify_more_variants() {
        for (text, kind) in [
            ("Permission denied (password).", ConnErrorKind::AuthFailed),
            (
                "Permission denied (publickey,password).",
                ConnErrorKind::AuthFailed,
            ),
            (
                "Timeout, server ovms.local not responding.",
                ConnErrorKind::Unreachable,
            ),
            (
                "ssh: connect to host ovms.local port 22: Operation timed out",
                ConnErrorKind::Unreachable,
            ),
            (
                "ssh: Could not resolve hostname ovms.local: nodename nor servname provided, or not known",
                ConnErrorKind::NameNotResolved,
            ),
            (
                "ssh: Could not resolve hostname ovms.local: Name does not resolve",
                ConnErrorKind::NameNotResolved,
            ),
        ] {
            assert_eq!(classify(text), Some(ConnError::new(kind, text)), "{text}");
        }
    }
    #[test]
    fn detail_is_the_first_error_line() {
        // Hinweis von ssh davor, zweite Passwort-Ablehnung danach: es zaehlt die erste
        // Fehlerzeile, ohne Zeilenende.
        let out = "Warning: Permanently added 'ovms.local' (RSA) to the list of known hosts.\r\n\
                   Permission denied, please try again.\r\n\
                   Permission denied, please try again.\r\n";
        assert_eq!(
            session_error(out),
            ConnError::new(
                ConnErrorKind::AuthFailed,
                "Permission denied, please try again."
            )
        );
        // Unbekannte Ursache: erste Zeile, die nicht von der Konsole stammt.
        let out = "Warning: Permanently added 'ovms.local' (RSA) to the list of known hosts.\n\
                   kex_exchange_identification: Connection closed by remote host\n\
                   Connection closed by ovms.local port 22\n";
        assert_eq!(
            session_error(out),
            ConnError::new(
                ConnErrorKind::Other,
                "kex_exchange_identification: Connection closed by remote host"
            )
        );
    }
    #[test]
    fn session_error_without_error_line() {
        assert_eq!(
            session_error(""),
            ConnError::new(ConnErrorKind::Other, "Keine Ausgabe vom OVMS.")
        );
        assert_eq!(
            session_error("\r\n \n"),
            ConnError::new(ConnErrorKind::Other, "Keine Ausgabe vom OVMS.")
        );
        // Begruessung und Echo, aber keine Metrikzeile.
        let out = "Welcome to the Open Vehicle Monitoring System (OVMS) - SSH Console\r\n\
                   Firmware: 3.3.006\r\nHardware: OVMS WIFI\r\n\r\r\n\
                   OVMS# metrics list v.b.soc\r\r\nOVMS# exit\r\nlogout\r\n";
        assert_eq!(
            session_error(out),
            ConnError::new(ConnErrorKind::Other, "Keine erwartete Antwort vom OVMS.")
        );
    }
    #[test]
    fn unreachable_has_no_values() {
        let r = StatusReport::unreachable(ConnError::new(ConnErrorKind::Timeout, "x"));
        assert!(!r.reachable);
        assert_eq!(
            r.error.as_ref().map(|e| e.kind),
            Some(ConnErrorKind::Timeout)
        );
        assert_eq!(
            (r.soc, r.real_soc, r.soh, r.odometer_km, r.live),
            (None, None, None, None, None)
        );
    }
    #[test]
    fn status_json_matches_frontend_contract() {
        // Feldnamen und Werte, wie die Oberflaeche sie liest (Spezifikation Bauschritt 2).
        let r = report(&[(SOC, "100%"), (ODOMETER, "12345km"), (IGNITION, "yes")]).unwrap();
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(
            v,
            serde_json::json!({
                "reachable": true,
                "error": null,
                "soc": 100.0,
                "real_soc": null,
                "soh": null,
                "odometer_km": 12345.0,
                "live": true
            })
        );
        let r = StatusReport::unreachable(ConnError::new(
            ConnErrorKind::NameNotResolved,
            "ssh: Could not resolve hostname ovms.local: Name or service not known",
        ));
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["reachable"], false);
        assert_eq!(v["error"]["kind"], "NameNotResolved");
        assert_eq!(
            v["error"]["detail"],
            "ssh: Could not resolve hostname ovms.local: Name or service not known"
        );
        for (kind, name) in [
            (ConnErrorKind::NameNotResolved, "NameNotResolved"),
            (ConnErrorKind::Unreachable, "Unreachable"),
            (ConnErrorKind::AuthFailed, "AuthFailed"),
            (ConnErrorKind::Timeout, "Timeout"),
            (ConnErrorKind::SshMissing, "SshMissing"),
            (ConnErrorKind::Other, "Other"),
        ] {
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
        }
    }
}
