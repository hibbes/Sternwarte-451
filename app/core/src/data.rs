use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Uds,
    Kwp,
}

#[derive(Deserialize)]
struct EcuRaw {
    name: String,
    icon: String,
    tx: String,
    rx: String,
    note: String,
    protocol: Protocol,
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    hint: Option<String>,
    #[serde(default)]
    safety: bool,
    #[serde(default)]
    read_only: bool,
}

pub struct Ecu {
    pub name: String,
    pub icon: String,
    pub tx: u16,
    pub rx: u16,
    pub note: String,
    pub protocol: Protocol,
    /// Kurzschluessel fuer modulbezogene Daten (z.B. "rdks" in ecu_codes.json).
    pub key: Option<String>,
    /// Bedienhinweis, der bei fehlender Antwort angezeigt wird.
    pub hint: Option<String>,
    /// Sicherheitsrelevant (Hochvolt, Crash-Hochvoltabschaltung, ESP/ABS, Lenkung): Loeschen
    /// nur nach einer zweiten, eigenen Rueckfrage, "Alle Fehler loeschen" ueberspringt es.
    pub safety: bool,
    /// Nur lesen (Airbag): kein Loeschknopf, clear_dtc lehnt ab, "Alle Fehler loeschen"
    /// ueberspringt es.
    pub read_only: bool,
}

const ECUS_JSON: &str = include_str!("../data/ecus.json");
const CODES_JSON: &str = include_str!("../data/obd_codes.json");
// smart-451-spezifische Klartexte, in EIGENEN Worten paraphrasiert (kein verbatimer
// OEM-Text). Schluessel = voller Code inkl. Subcode (UDS: B1F6716, KWP: B1088).
const SMART_JSON: &str = include_str!("../data/smart_codes.json");
// Modulbezogene Klartexte (eigene Worte), Schluessel = Ecu::key. Bewusst NICHT in
// smart_codes.json, damit gleichlautende Codes anderer Module diese Texte nicht erben.
const ECU_CODES_JSON: &str = include_str!("../data/ecu_codes.json");

fn hex16(s: &str) -> u16 {
    u16::from_str_radix(s.trim_start_matches("0x"), 16)
        .unwrap_or_else(|_| panic!("ungueltige Hex-Adresse in ecus.json: {s}"))
}

pub fn ecus() -> Vec<Ecu> {
    let raw: Vec<EcuRaw> = serde_json::from_str(ECUS_JSON).expect("ecus.json");
    raw.into_iter()
        .map(|r| Ecu {
            name: r.name,
            icon: r.icon,
            tx: hex16(&r.tx),
            rx: hex16(&r.rx),
            note: r.note,
            protocol: r.protocol,
            key: r.key,
            hint: r.hint,
            safety: r.safety,
            read_only: r.read_only,
        })
        .collect()
}

pub fn generic_desc(code: &str) -> Option<String> {
    let map: HashMap<String, String> = serde_json::from_str(CODES_JSON).expect("obd_codes.json");
    map.get(code).cloned()
}

/// Loeschbefehl (clearDiagnosticInformation) je Protokoll:
/// UDS = `14 FF FF FF` (alle Gruppen), KWP2000 = `14 FF 00` (alle Gruppen).
pub fn clear_request(protocol: Protocol) -> &'static str {
    match protocol {
        Protocol::Uds => "14FFFFFF",
        Protocol::Kwp => "14FF00",
    }
}

/// smart-451-spezifischer Klartext zu einem vollen Code (inkl. Subcode), oder None.
pub fn smart_desc(code: &str) -> Option<String> {
    let map: HashMap<String, String> = serde_json::from_str(SMART_JSON).expect("smart_codes.json");
    map.get(code).cloned()
}

fn ecu_codes() -> HashMap<String, HashMap<String, String>> {
    serde_json::from_str(ECU_CODES_JSON).expect("ecu_codes.json")
}

/// Modulbezogener Klartext (Modul-key aus ecus.json, z.B. "rdks"), oder None.
pub fn ecu_desc(key: &str, code: &str) -> Option<String> {
    ecu_codes().get(key).and_then(|m| m.get(code)).cloned()
}

/// Hat das Modul `key` eine eigene Klartext-Tabelle in ecu_codes.json? Dann gelten fuer
/// seine Codes nur diese Texte, nie die globalen eines anderen Moduls.
pub fn has_ecu_codes(key: &str) -> bool {
    ecu_codes().contains_key(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visible_names_and_hints_use_real_umlauts() {
        // Name und Hinweis stehen in der Oberflaeche (Karte, Rueckfragen, Meldungen,
        // Dateiname des Befunds): echte Umlaute, keine Umschreibung.
        for e in ecus() {
            for t in [Some(e.name.as_str()), e.hint.as_deref()]
                .into_iter()
                .flatten()
            {
                let lower = t.to_lowercase();
                for bad in [
                    "geraet", "waehl", "rueck", "zuend", "loesch", "fuer", "pruef",
                ] {
                    assert!(!lower.contains(bad), "{t}: {bad}");
                }
            }
        }
        assert!(ecus().iter().any(|e| e.name == "Ladegerät (NLG6)"));
    }
    #[test]
    fn ecus_loaded() {
        let e = ecus();
        assert_eq!(e.len(), 14);
        // Alle vierzehn Adressen + Protokolle pruefen, damit ein Tippfehler auffaellt.
        for (needle, tx, rx, proto) in [
            ("BMS", 0x7E7u16, 0x7EFu16, Protocol::Uds),
            ("CEPC", 0x7E5, 0x7ED, Protocol::Uds),
            ("Inverter", 0x7E6, 0x7EE, Protocol::Uds),
            ("NLG6", 0x61A, 0x483, Protocol::Uds),
            ("Telematik", 0x75A, 0x4AB, Protocol::Uds),
            ("Kombiinstrument", 0x782, 0x783, Protocol::Kwp),
            ("Schalthebel", 0x788, 0x789, Protocol::Kwp),
            ("Klima", 0x7A2, 0x7A3, Protocol::Kwp),
            ("CSHV", 0x62D, 0x62F, Protocol::Uds),
            ("RDKS", 0x6B8, 0x4F8, Protocol::Kwp),
            // Am 26.09.2026 bei eingeschalteter Zuendung am Auto bestaetigt (1802FF00, 1A87).
            ("SAM", 0x7A0, 0x7A1, Protocol::Kwp),
            ("ESP", 0x784, 0x785, Protocol::Kwp),
            ("EPS", 0x796, 0x797, Protocol::Kwp),
            // Am 26.09.2026 bei Zuendung an: 1802FF00 ohne Fehler, 1A87 mit A 451 901 25 01.
            ("Airbag", 0x7A4, 0x7A5, Protocol::Kwp),
        ] {
            let ecu = e
                .iter()
                .find(|x| x.name.contains(needle))
                .unwrap_or_else(|| panic!("{needle} fehlt"));
            assert_eq!((ecu.tx, ecu.rx), (tx, rx), "Adresse fuer {needle} falsch");
            assert_eq!(ecu.protocol, proto, "Protokoll fuer {needle} falsch");
        }
    }
    #[test]
    fn ecu_key_and_hint_optional() {
        let e = ecus();
        let rdks = e
            .iter()
            .find(|x| x.name.contains("RDKS"))
            .expect("RDKS fehlt");
        assert_eq!(rdks.key.as_deref(), Some("rdks"));
        assert!(
            rdks.hint.as_deref().unwrap_or("").contains("Zündung"),
            "RDKS-Hinweis zur Zuendung fehlt"
        );
        // Module ohne die neuen Felder laden weiter, mit None statt Panik.
        let bms = e
            .iter()
            .find(|x| x.name.contains("BMS"))
            .expect("BMS fehlt");
        assert!(bms.key.is_none() && bms.hint.is_none());
    }
    #[test]
    fn ignition_modules_have_key_and_hint() {
        // SAM, ESP und Lenkung schweigen ohne Zuendung wie das RDKS; der key traegt die
        // modulbezogenen Klartexte.
        let e = ecus();
        for (key, tx) in [
            ("sam", 0x7A0u16),
            ("esp", 0x784),
            ("eps", 0x796),
            ("airbag", 0x7A4),
        ] {
            let ecu = e
                .iter()
                .find(|x| x.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("Modul mit key {key} fehlt"));
            assert_eq!(ecu.tx, tx, "{key}");
            assert_eq!(ecu.protocol, Protocol::Kwp, "{key}");
            assert_eq!(
                ecu.hint.as_deref(),
                Some("Antwortet nur bei eingeschalteter Zündung."),
                "{key}"
            );
        }
    }
    #[test]
    fn real_answers_come_from_the_listed_addresses() {
        // Die Kopfzeile "<tx>[<rx>]" der echten Antworten vom 26.09. passt zum Modul-key.
        use crate::testdata::{AIRBAG_1802, EPS_1802, ESP_1802, SAM_1802};
        let e = ecus();
        for (key, out) in [
            ("sam", SAM_1802),
            ("esp", ESP_1802),
            ("eps", EPS_1802),
            ("airbag", AIRBAG_1802),
        ] {
            let ecu = e
                .iter()
                .find(|x| x.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("Modul mit key {key} fehlt"));
            let head = format!("{:x}[{:x}] 1802ff00:", ecu.tx, ecu.rx);
            assert!(
                out.starts_with(&head),
                "{key}: {head} passt nicht zu {out:?}"
            );
        }
    }
    #[test]
    fn safety_class_only_for_hv_crash_esp_and_steering() {
        // Sicherheitsrelevant (zweite Rueckfrage vor dem Loeschen): Crash-Hochvoltabschaltung,
        // Hochvolt-Batterie, ESP/ABS und elektrische Lenkung, sonst keines.
        let mut safe: Vec<u16> = ecus().iter().filter(|e| e.safety).map(|e| e.tx).collect();
        safe.sort_unstable();
        assert_eq!(safe, [0x62D, 0x784, 0x796, 0x7E7]);
    }
    #[test]
    fn airbag_is_read_only_and_the_only_one() {
        // Airbag-Fehler loescht die App nie: nur lesen, kein Loeschknopf, clear_dtc lehnt ab.
        let e = ecus();
        let ro: Vec<&Ecu> = e.iter().filter(|x| x.read_only).collect();
        assert_eq!(ro.len(), 1);
        let airbag = ro[0];
        assert_eq!(
            airbag.name,
            "Airbag / Rückhaltesysteme (sehr wahrscheinlich)"
        );
        assert_eq!((airbag.tx, airbag.rx), (0x7A4, 0x7A5));
        assert_eq!(airbag.key.as_deref(), Some("airbag"));
        assert_eq!(airbag.icon, "airbag");
    }
    #[test]
    fn cshv_is_the_crash_hv_shutoff_not_a_distributor() {
        // 0x62D ist der Hochvolt-Crashsensor (Daimler-Name CSHV451EV), kein
        // "HV-Verteiler".
        let e = ecus();
        let cshv = e.iter().find(|x| x.tx == 0x62D).expect("CSHV fehlt");
        assert_eq!(cshv.name, "Crash-Hochvoltabschaltung (CSHV)");
        assert_eq!(cshv.note, "Hochvolt-Crashsensor");
        assert!(
            e.iter()
                .all(|x| !x.name.contains("Verteiler") && !x.note.contains("Verteiler")),
            "Verteiler-Name noch vorhanden"
        );
    }
    #[test]
    fn ecu_names_unique() {
        // find_ecu sucht per Name: zwei gleiche Namen wuerden das falsche Modul loeschen.
        let e = ecus();
        let mut names: Vec<&str> = e.iter().map(|x| x.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), e.len());
    }
    #[test]
    fn ecu_desc_is_module_scoped() {
        // Sensor 3 = hinten links (Werkstatt-Nummerierung A69/1 bis A69/4).
        let d = ecu_desc("rdks", "U1164").expect("U1164 fuer rdks fehlt");
        assert!(d.contains("hinten links"), "falsches Rad: {d}");
        assert!(ecu_desc("rdks", "U1162").unwrap().contains("vorne links"));
        assert!(ecu_desc("rdks", "U1165").unwrap().contains("hinten rechts"));
        // Gleicher Code, anderes Modul: kein RDKS-Text.
        assert!(ecu_desc("klima", "U1164").is_none());
        // RDKS-Code ohne bekannten Klartext.
        assert!(ecu_desc("rdks", "B2279").is_none());
    }
    #[test]
    fn same_code_means_different_things_per_module() {
        // C1502: in der Lenkung fehlt die ESP-Botschaft 0x300, im ESP ist die
        // Variantencodierung im RAM zerstoert.
        let eps = ecu_desc("eps", "C1502").expect("C1502 fuer eps fehlt");
        assert!(eps.contains("0x300") && eps.contains("ESP"), "{eps}");
        assert!(!eps.contains("Variante"), "{eps}");
        let esp = ecu_desc("esp", "C1502").expect("C1502 fuer esp fehlt");
        assert!(esp.contains("Variantencodierung"), "{esp}");
        assert!(ecu_desc("eps", "C1511").unwrap().contains("0x212"));
        // Nur im ESP: die Lenkung kennt C1590 nicht.
        assert!(ecu_desc("esp", "C1590").is_some());
        assert!(ecu_desc("eps", "C1590").is_none());
    }
    #[test]
    fn kombi_b1101_is_the_can_bus_not_the_climate_ptc() {
        // B1101 heisst in der Klima "PTC-Temperatursensor", im Kombiinstrument "CAN-C aus".
        // Das Kombiinstrument hat deshalb eine eigene Tabelle.
        let e = ecus();
        let ki = e
            .iter()
            .find(|x| x.tx == 0x782)
            .expect("Kombiinstrument fehlt");
        assert_eq!(ki.key.as_deref(), Some("ki"));
        let d = ecu_desc("ki", "B1101").expect("B1101 fuer ki fehlt");
        assert!(d.contains("CAN-C") && !d.contains("PTC"), "{d}");
        assert!(smart_desc("B1101").is_some_and(|t| t.contains("PTC")));
        // Die uebrigen Kombi-Codes behalten ihren Text.
        assert_eq!(ecu_desc("ki", "B1103"), smart_desc("B1103"));
    }
    #[test]
    fn sam_b1720_is_the_key_battery() {
        let d = ecu_desc("sam", "B1720").expect("B1720 fuer sam fehlt");
        assert!(d.contains("Schlüsselbatterie"), "{d}");
        assert!(d.contains("schwach"), "{d}");
    }
    #[test]
    fn module_tables_complete_and_clean() {
        // Je Modul alle Codes seines Abschnitts der Codeliste (Anzahl je Abschnitt).
        let map = ecu_codes();
        for (key, n) in [
            ("rdks", 4usize),
            ("sam", 46),
            ("esp", 111),
            ("eps", 20),
            ("ki", 30),
        ] {
            assert!(has_ecu_codes(key), "{key}");
            let t = &map[key];
            assert_eq!(t.len(), n, "{key}");
            for (code, text) in t {
                let b = code.as_bytes();
                assert!(
                    b.len() == 5
                        && b"PCBU".contains(&b[0])
                        && code[1..]
                            .bytes()
                            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase()),
                    "{key}: Code {code}"
                );
                assert!(!text.trim().is_empty(), "{key} {code}: leer");
                // Keine Gedankenstriche als Satztrenner.
                assert!(
                    !text.contains(['\u{2014}', '\u{2013}']),
                    "{key} {code}: {text}"
                );
            }
        }
        // Module ohne eigene Tabelle.
        assert!(!has_ecu_codes("klima"));
        assert!(!has_ecu_codes(""));
    }
    #[test]
    fn generic_lookup() {
        assert!(generic_desc("U0100").is_some());
        assert!(generic_desc("P1234").is_none());
    }
    #[test]
    fn clear_requests() {
        assert_eq!(clear_request(Protocol::Uds), "14FFFFFF");
        assert_eq!(clear_request(Protocol::Kwp), "14FF00");
    }
    #[test]
    fn smart_desc_lookup() {
        // KWP-Code (5-stellig) und UDS-Code inkl. Subcode (7-stellig).
        assert!(smart_desc("B1088").is_some());
        assert!(smart_desc("B1F6716").is_some());
        assert!(smart_desc("Z9999").is_none());
    }
}
