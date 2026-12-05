//! Echte Daten vom Auto (26.09.2026) fuer die Tests mehrerer Module.

// Echter Mitschnitt vom 26.09.2026 (vfs cat, Filter 1:4f8 1:6b8), unveraendert.
pub const CRTD_REAL: &str = "\
1790411954.358326 CXX OVMS CRTD
1790411954.358326 CVR 3.1
1790411954.369086 1CXX Info Type:vfs Format:crtd(discard) Filter:1:4f8 1:6b8  Vehicle:SE Path:/sd/n88.crtd
1790411962.569066 1T11 6B8 03 17 a2 79
1790411962.571072 1R11 4F8 10 10 57 01 a2 79 20 01
1790411962.575935 1T11 6B8 30 00 00
1790411962.579484 1R11 4F8 21 13 53 13 a2 10 0d ff
1790411962.591277 1R11 4F8 22 ff ff ff 0f 06 04 46
1790411971.567506 1T11 6B8 03 17 d1 65
1790411971.571031 1R11 4F8 10 10 57 01 d1 65 20 00
1790411971.572901 1T11 6B8 30 00 00
1790411971.579269 1R11 4F8 21 13 5d 13 95 11 4d 00
1790411971.591061 1R11 4F8 22 5c d2 a4 0f 06 04 46
1790412016.576072 1T11 6B8 03 17 d1 31
1790412016.578517 1R11 4F8 10 10 57 01 d1 31 20 00
1790412016.585523 1T11 6B8 30 00 00
1790412016.590408 1R11 4F8 21 13 53 13 53 01 ff 00
1790412016.598654 1R11 4F8 22 00 00 01 0f 06 04 46
1790412021.590349 1T11 6B8 03 17 d1 64
1790412021.598816 1R11 4F8 10 10 57 01 d1 64 20 00
1790412021.601007 1T11 6B8 30 00 00
1790412021.608797 1R11 4F8 21 13 5e 13 a3 13 0a 00
1790412021.618474 1R11 4F8 22 5c e8 9b 0f 06 04 46
";

// Reassemblierte Nachrichten (16 Byte), von Hand aus dem Mitschnitt abgelesen.
pub const MSG_A279: [u8; 16] = [
    0x57, 0x01, 0xA2, 0x79, 0x20, 0x01, 0x13, 0x53, 0x13, 0xA2, 0x10, 0x0D, 0xFF, 0xFF, 0xFF, 0xFF,
];
pub const MSG_D131: [u8; 16] = [
    0x57, 0x01, 0xD1, 0x31, 0x20, 0x00, 0x13, 0x53, 0x13, 0x53, 0x01, 0xFF, 0x00, 0x00, 0x00, 0x01,
];
pub const MSG_D164: [u8; 16] = [
    0x57, 0x01, 0xD1, 0x64, 0x20, 0x00, 0x13, 0x5E, 0x13, 0xA3, 0x13, 0x0A, 0x00, 0x5C, 0xE8, 0x9B,
];
pub const MSG_D165: [u8; 16] = [
    0x57, 0x01, 0xD1, 0x65, 0x20, 0x00, 0x13, 0x5D, 0x13, 0x95, 0x11, 0x4D, 0x00, 0x5C, 0xD2, 0xA4,
];

// Echte Antworten auf 1802FF00 vom 26.09.2026 (Zuendung an), unveraendert aus der
// OVMS-Sitzung: SAM mit einem Fehler (97 20 = B1720, Status 20), ESP ohne Fehler,
// Lenkung mit zwei Fehlern (55 02 = C1502, 55 11 = C1511, Status je 30).
pub const SAM_1802: &str = "7a0[7a1] 1802ff00: Response:\n01 97 20 20                                     | ..              \n";
pub const ESP_1802: &str = "784[785] 1802ff00: Response:\n00                                              | .               \n";
pub const EPS_1802: &str = "796[797] 1802ff00: Response:\n02 55 02 30 55 11 30                            | .U.0U.0         \n";
// Airbag (sehr wahrscheinlich, 0x7A4), Zuendung an: kein Fehler gespeichert.
pub const AIRBAG_1802: &str = "7a4[7a5] 1802ff00: Response:\n00                                              | .               \n";

// Echte Ausgaben von Mehrbefehls-Sitzungen (Befehle ueber stdin) vom 26.09.2026, Bytes
// unveraendert (CRLF, Echo der Eingabe mit "\r\r"). Nur Ausschnitte ohne FIN und ohne
// Kilometerstand-Metrik: keine Zeilen zu 0x560 und 0x6FA (FIN-Teile), keine
// 1A87-Antworten, kein v.p.odometer, kein Hostname (Test unten). Die Zeitangaben der
// Fehler (19 06) enthalten, wie sie sind, Kilometerwerte auf 16 km genau.
// Fehler lesen (UDS 1902FF, KWP 1081 und 1802FF00), Echo ohne Prompt.
pub const SESSION_READ: &str = include_str!("../testdata/ovms_read_session.txt");
// Zeitangaben und Snapshots (19 04 abgelehnt, 19 06 mit Daten).
pub const SESSION_EXTENDED: &str = include_str!("../testdata/ovms_extended_session.txt");
// Loeschen: UDS 14FFFFFF und 190208, Klima 1092, 14FF00, 1081, 1802FF00.
pub const SESSION_CLEAR: &str = include_str!("../testdata/ovms_clear_session.txt");
// Gefilterter Auszug (nur Kopf- und Datenzeilen): SAM, ESP, Lenkung, PLGW ohne Antwort.
pub const SESSION_PROBE: &str = include_str!("../testdata/ovms_probe_session.txt");
// Suchlauf mit Begruessung und Prompt "OVMS# " vor jedem Echo.
pub const SESSION_SCAN: &str = include_str!("../testdata/ovms_scan_session.txt");

// Zellwerte des Hochvoltakkus vom 23.10.2026, Bytes unveraendert: Sitzung mit
// `metrics list v.b.`, `v.e.on`, `v.c.charging` und `m.monotonic`. Ohne FIN (nie
// `metrics list xse` oder `mybms` abfragen, xse.mybms.batt.vin ist die FIN).
// Zuendung an (ca. 19:45), CRLF und Echo mit "\r\r" wie ueber SSH.
pub const SESSION_CELLS_AWAKE: &str = include_str!("../testdata/ovms_cells_awake_session.txt");
// Bus schlief (19:31): letzter Stand mit aelteren, zwischengespeicherten Kapazitaeten.
pub const SESSION_CELLS_ASLEEP: &str = include_str!("../testdata/ovms_cells_asleep_session.txt");

// Fahrzeugstatus vom 23.10.2026, Auto schlief: Sitzung mit den sechs Befehlen aus
// ovms::STATUS_COMMANDS, CRLF und Echo mit "\r\r" wie ueber SSH. Einzige Aenderung: der
// Kilometerstand ist durch den Platzhalter 12345 km ersetzt (Test unten), echte
// Kilometerstaende gehoeren nicht ins Repo.
pub const SESSION_STATUS_ASLEEP: &str = include_str!("../testdata/ovms_status_asleep_session.txt");
/// Platzhalter fuer den Kilometerstand in SESSION_STATUS_ASLEEP.
pub const ODOMETER_PLACEHOLDER: &str = "12345km";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_sessions_carry_no_vehicle_identity_or_mileage_metric() {
        for (name, s) in [
            ("read", SESSION_READ),
            ("extended", SESSION_EXTENDED),
            ("clear", SESSION_CLEAR),
            ("probe", SESSION_PROBE),
            ("scan", SESSION_SCAN),
            ("cells awake", SESSION_CELLS_AWAKE),
            ("cells asleep", SESSION_CELLS_ASLEEP),
        ] {
            let lower = s.to_lowercase();
            // Kilometerstand als Metrik, FIN (smart: WME...), FIN-Botschaften und
            // Teilenummern-Antworten gehoeren nicht in die Testdaten.
            for bad in ["odometer", "wme", "560[", "6fa[", "1a87:", "mybms", "vin"] {
                assert!(!lower.contains(bad), "{name}: {bad}");
            }
        }
    }

    #[test]
    fn charge_testdata_carry_no_vehicle_identity() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
        let mut n = 0;
        for e in std::fs::read_dir(dir).expect("testdata") {
            let path = e.expect("Eintrag").path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if !(name.starts_with("charge_") && name.ends_with(".csv")) {
                continue;
            }
            n += 1;
            let lower = std::fs::read_to_string(&path)
                .expect("lesbar")
                .to_lowercase();
            for bad in ["wme", "odometer", "vin", "mybms"] {
                assert!(!lower.contains(bad), "{name}: {bad}");
            }
        }
        assert!(n >= 7, "zu wenige Ladetestdaten: {n}");
    }

    #[test]
    fn status_session_carries_only_the_mileage_placeholder() {
        // Die Status-Sitzung fragt v.p.odometer ab. Erlaubt sind nur das Echo des Befehls und
        // die Zeile mit dem Platzhalter; alles andere wie bei den uebrigen Sitzungen.
        let lower = SESSION_STATUS_ASLEEP.to_lowercase();
        for bad in ["wme", "560[", "6fa[", "1a87:", "mybms", "vin"] {
            assert!(!lower.contains(bad), "status: {bad}");
        }
        let odo: Vec<&str> = SESSION_STATUS_ASLEEP
            .lines()
            .map(str::trim)
            .filter(|l| l.contains("odometer"))
            .collect();
        assert_eq!(odo.len(), 2, "{odo:?}");
        assert_eq!(odo[0], "OVMS# metrics list v.p.odometer");
        let (name, value) = odo[1].split_once(char::is_whitespace).expect("Wert");
        assert_eq!((name, value.trim()), ("v.p.odometer", ODOMETER_PLACEHOLDER));
        // Keine weitere Zahl mit Kilometer- oder Meilen-Einheit.
        let distances = lower
            .split(|c: char| c.is_whitespace())
            .filter(|w| w.ends_with("km") || w.ends_with("mi"))
            .count();
        assert_eq!(distances, 1);
    }
}
